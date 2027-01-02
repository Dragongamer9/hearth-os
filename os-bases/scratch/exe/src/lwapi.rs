//! shlwapi: small helpers for paths, texts and addresses of the web that nearly every ordinary program uses. What each does is its page on learn.microsoft.com.

use crate::{file, k32, path, user::convert::put_most, win::*};

/// A letter of either kind: most of these functions have a version for each.
trait Letter: Copy + PartialEq + Default + 'static { fn n(self) -> u32; fn of(n: u32) -> Self; fn said(t: &[Self]) -> String; fn made(t: &str) -> Vec<Self>; }
impl Letter for u16 { fn n(self) -> u32 { self as u32 } fn of(n: u32) -> u16 { n as u16 } fn said(t: &[u16]) -> String { String::from_utf16_lossy(t) } fn made(t: &str) -> Vec<u16> { w(t) } }
impl Letter for u8 { fn n(self) -> u32 { self as u32 } fn of(n: u32) -> u8 { n as u8 } fn said(t: &[u8]) -> String { String::from_utf8_lossy(t).into_owned() } fn made(t: &str) -> Vec<u8> { t.as_bytes().to_vec() } }

const MOST: usize = 260;
unsafe fn all<'a, T: Letter>(p: *const T) -> &'a [T] { if p.is_null() { return &[] } let mut n = 0; while (*p.add(n)).n() != 0 { n += 1; } std::slice::from_raw_parts(p, n) }
unsafe fn said<T: Letter>(p: *const T) -> String { T::said(all(p)) }
/// A text in place of the one that's there. (every path's room is at least as long as the longest one may be)
unsafe fn set<T: Letter>(p: *mut T, t: &str) -> bool { let v = T::made(t); if v.len() >= MOST { return false } put_most(&v, p, MOST, true); true }
fn small(c: u32) -> u32 { char::from_u32(c).map_or(c, |c| { let mut l = c.to_lowercase(); match (l.next(), l.next()) { (Some(x), None) => x as u32, _ => c as u32 } }) }
fn is(c: u32, x: char) -> bool { c == x as u32 }
fn bar(c: u32) -> bool { is(c, '\\') || is(c, '/') }

// ---- paths, as texts only: none of these looks at the disk, unless its name says so
/// Where the last part's "." is, or the end.
fn dot<T: Letter>(t: &[T]) -> usize { let mut at = None; for (i, c) in t.iter().enumerate() { let c = c.n(); if is(c, '.') { at = Some(i); } else if bar(c) || is(c, ' ') { at = None; } } at.unwrap_or(t.len()) }
/// Where the last part begins: what's after a \ or a : with something behind it.
fn last<T: Letter>(t: &[T]) -> usize { let mut at = 0; for i in 1..t.len() { if (bar(t[i - 1].n()) || is(t[i - 1].n(), ':')) && !bar(t[i].n()) { at = i; } } at }
/// How much of a path is its root: "C:\", "\\server\share", "\", or nothing.
fn root(t: &str) -> usize {
    let b = t.as_bytes();
    if let Some(r) = t.strip_prefix("\\\\") { let a = r.find('\\').unwrap_or(r.len()); return 2 + r[a..].strip_prefix('\\').map_or(a, |x| a + 1 + x.find('\\').unwrap_or(x.len())) }
    if b.len() > 1 && b[1] == b':' && b[0].is_ascii_alphabetic() { return if b.get(2).is_some_and(|c| bar(*c as u32)) { 3 } else { 2 } }
    if b.first().is_some_and(|c| bar(*c as u32)) { 1 } else { 0 }
}
/// Without the last part, and without the \ before it unless that's the root's. Nothing when there's nothing to take off.
fn folder(t: &str) -> Option<&str> {
    let r = root(t);
    if r == t.len() { return None }
    let cut = t[r..].rfind(['\\', '/']).map_or(r, |i| r + i);
    Some(&t[..cut])
}
/// "." and ".." worked out.
fn clean(t: &str) -> String {
    let (top, rest) = t.split_at(root(t));
    let mut v: Vec<&str> = Vec::new();
    let end = rest.ends_with('\\');
    for p in rest.split('\\') { match p { "." => {} ".." => { v.pop(); } "" if v.is_empty() => {} p => v.push(p) } }
    while v.last().is_some_and(|p| p.is_empty()) { v.pop(); }
    let mut s = v.join("\\");
    if end && !s.is_empty() { s.push('\\'); }
    let gap = if top.starts_with("\\\\") && !s.is_empty() { "\\" } else { "" };
    let s = format!("{top}{gap}{s}");
    if s.is_empty() { "\\".into() } else { s }
}
fn joined(a: &str, b: &str) -> String {
    let b2 = b.trim_start_matches('\\');
    let s = if b.is_empty() { a.to_string() } else if b.starts_with("\\\\") || root(b) > 1 { b.to_string() } else if b.starts_with('\\') { format!("{}\\{b2}", a[..root(a)].trim_end_matches('\\')) } else if a.is_empty() { b.to_string() } else { format!("{}\\{b}", a.trim_end_matches('\\')) };
    clean(&s)
}
/// How long the beginning is that both have, in whole parts.
fn common(a: &str, b: &str) -> usize {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let same = |i: usize| match (x.get(i), y.get(i)) { (Some(p), Some(q)) => small(*p as u32) == small(*q as u32) || bar(*p as u32) && bar(*q as u32), _ => false };
    let end = |v: &[char], i: usize| v.get(i).is_none_or(|c| bar(*c as u32));
    let (mut i, mut n) = (0, 0);
    loop { if end(&x, i) && end(&y, i) { n = i; } if !same(i) { break } i += 1; }
    // (of a drive alone its \ counts too)
    let n = if n == 2 && x[1] == ':' { if same(2) { 3 } else { 0 } } else { n };
    x[..n].iter().map(|c| c.len_utf8()).sum()
}
fn from_to(from: &str, from_folder: bool, to: &str, to_folder: bool) -> Option<String> {
    let from = if from_folder { from.trim_end_matches('\\') } else { folder(from).unwrap_or(from) };
    let n = common(from, to);
    if n == 0 { return None }
    let (a, b) = (from[n.min(from.len())..].trim_matches('\\'), to[n..].trim_start_matches('\\'));
    let up = if a.is_empty() { 0 } else { a.split('\\').count() };
    let _ = to_folder;
    Some(if up == 0 { if b.is_empty() { ".".into() } else { format!(".\\{b}") } } else { let u = vec![".."; up].join("\\"); if b.is_empty() { u } else { format!("{u}\\{b}") } })
}
/// A path in no more letters than that: what's left out in the middle is three dots.
fn compact(t: &str, most: usize) -> String {
    let v: Vec<char> = t.chars().collect();
    if v.len() <= most { return t.into() }
    if most <= 3 { return "...".chars().take(most).collect() }
    let at = last(&w(t)).saturating_sub(1);
    let name: Vec<char> = t.encode_utf16().skip(at).collect::<Vec<_>>().as_slice().iter().map(|c| char::from_u32(*c as u32).unwrap_or('?')).collect();
    if name.len() + 3 <= most { let n = most - 3 - name.len(); return v[..n].iter().chain(&['.', '.', '.']).chain(&name).collect() }
    if most <= 6 { return v[..most - 3].iter().collect::<String>() + "..." }
    "...".to_string() + &name[..most - 6].iter().collect::<String>() + "..."
}
fn fits_any(name: &str, all: &str) -> bool { let name = name.rsplit('\\').next().filter(|_| !all.contains('\\')).unwrap_or(name); all.split(';').map(|p| p.trim_start()).any(|p| file::fits(name, p)) }
/// Where the program's own words begin in a line: after the first space that's outside of "".
fn args<T: Letter>(t: &[T]) -> usize { let mut inside = false; for (i, c) in t.iter().enumerate() { if is(c.n(), '"') { inside = !inside; } else if is(c.n(), ' ') && !inside { return i + 1 } } t.len() }
/// The longest folder of those that have a name, with that name in its place.
fn with_name(t: &str) -> Option<String> {
    ["APPDATA", "LOCALAPPDATA", "USERPROFILE", "ALLUSERSPROFILE", "ProgramFiles", "SystemRoot", "SystemDrive"].iter().filter_map(|n| k32::env_get(n).map(|v| (v, n))).filter(|(v, _)| !v.is_empty() && common(t, v) == v.len()).max_by_key(|x| x.0.len()).map(|(v, n)| format!("%{n}%{}", &t[v.len()..]))
}

unsafe fn find_ext<T: Letter>(p: *const T) -> *const T { if p.is_null() { return p } p.add(dot(all(p))) }
unsafe fn find_name<T: Letter>(p: *const T) -> *const T { if p.is_null() { return p } p.add(last(all(p))) }
unsafe fn no_name<T: Letter>(p: *mut T) -> i32 { if p.is_null() { return 0 } let t = said(p); match folder(&t) { Some(f) => { *p.add(T::made(f).len()) = T::default(); 1 } None => 0 } }
unsafe fn strip<T: Letter>(p: *mut T) { let n = last(all(p)); let v = all(p)[n..].to_vec(); put_most(&v, p, MOST, true); }
unsafe fn to_root<T: Letter>(p: *mut T) -> i32 { if p.is_null() { return 0 } let t = said(p); let r = root(&t); *p.add(T::made(&t[..r]).len()) = T::default(); (r > 0) as i32 }
unsafe fn append<T: Letter>(p: *mut T, more: *const T) -> i32 { if p.is_null() || more.is_null() { return 0 } let m = said(more); let m = if m.starts_with("\\\\") { m.as_str() } else { m.trim_start_matches('\\') }; set(p, &joined(&said(p), m)) as i32 }
unsafe fn combine<T: Letter>(to: *mut T, a: *const T, b: *const T) -> *mut T { if to.is_null() { return to } if a.is_null() && b.is_null() || !set(to, &joined(&said(a), &said(b))) { *to = T::default(); return std::ptr::null_mut() } to }
unsafe fn cleaned<T: Letter>(to: *mut T, t: *const T) -> i32 { if to.is_null() || t.is_null() { set_error(err::PARAMETER); return 0 } set(to, &clean(&said(t))) as i32 }
unsafe fn no_ext<T: Letter>(p: *mut T) { if !p.is_null() { *p.add(dot(all(p))) = T::default(); } }
unsafe fn new_ext<T: Letter>(p: *mut T, e: *const T) -> i32 { let (t, e) = (all(p), said(e)); let n = dot(t); let t = T::said(&t[..n]) + &e; set(p, &t) as i32 }
unsafe fn add_ext<T: Letter>(p: *mut T, e: *const T) -> i32 { let t = all(p); if dot(t) != t.len() { return 0 } let t = T::said(t) + &if e.is_null() { ".exe".into() } else { said(e) }; set(p, &t) as i32 }
unsafe fn add_bar<T: Letter>(p: *mut T) -> *mut T { let n = all(p).len(); if n > 0 && is((*p.add(n - 1)).n(), '\\') { return p.add(n) } if n + 1 >= MOST { return std::ptr::null_mut() } *p.add(n) = T::of('\\' as u32); *p.add(n + 1) = T::default(); p.add(n + 1) }
unsafe fn no_bar<T: Letter>(p: *mut T) -> *mut T { let n = all(p).len(); if n == 0 { return p } let e = p.add(n - 1); if is((*e).n(), '\\') { let t = said(p); if root(&t) < t.len() { *e = T::default(); } e } else { p.add(n) } }
unsafe fn quote<T: Letter>(p: *mut T) -> i32 { let t = said(p); if !t.contains(' ') { return 0 } set(p, &format!("\"{t}\"")) as i32 }
unsafe fn unquote<T: Letter>(p: *mut T) -> i32 { let t = said(p); match t.strip_prefix('"').and_then(|t| t.strip_suffix('"')) { Some(t) => { let v = T::made(t); put_most(&v, p, v.len() + 1, true); 1 } None => 0 } }
unsafe fn blanks<T: Letter>(p: *mut T) { let v = T::made(said(p).trim_matches(' ')); put_most(&v, p, v.len() + 1, true); }
unsafe fn relative<T: Letter>(to: *mut T, a: *const T, ka: u32, b: *const T, kb: u32) -> i32 { match from_to(&said(a), ka & 16 != 0, &said(b), kb & 16 != 0) { Some(t) => set(to, &t) as i32, None => { if !to.is_null() { *to = T::default(); } 0 } } }
unsafe fn prefix<T: Letter>(a: *const T, b: *const T, to: *mut T) -> i32 { let t = said(a); let n = common(&t, &said(b)); let v = T::made(&t[..n]); if !to.is_null() { put_most(&v, to, MOST, true); } v.len() as i32 }
unsafe fn is_prefix<T: Letter>(a: *const T, b: *const T) -> i32 { let t = said(a); (!t.is_empty() && common(&t, &said(b)) >= t.trim_end_matches('\\').len().max(root(&t))) as i32 }
fn kind_of(c: u32) -> u32 { match char::from_u32(c) { Some('"' | '<' | '>' | '|' | '\0'..='\x1f') => 0, Some('*' | '?') => 4, Some('\\' | '/' | ':') => 8, Some(' ' | ',' | ';' | '=' | '+' | '[' | ']') => 1, _ => 3 } }

// ---- texts
unsafe fn first<T: Letter>(p: *const T, f: impl Fn(u32) -> bool) -> *const T { match all(p).iter().position(|c| f(c.n())) { Some(i) => p.add(i), None => std::ptr::null() } }
unsafe fn last_of<T: Letter>(p: *const T, end: *const T, f: impl Fn(u32) -> bool) -> *const T { if p.is_null() { return p } let t = if end.is_null() { all(p) } else { std::slice::from_raw_parts(p, (end as usize - p as usize) / size_of::<T>()) }; match t.iter().rposition(|c| f(c.n())) { Some(i) => p.add(i), None => std::ptr::null() } }
unsafe fn inside<T: Letter>(p: *const T, what: *const T, whole: bool) -> *const T { let (t, x) = (all(p), all(what)); if p.is_null() || x.is_empty() || x.len() > t.len() { return std::ptr::null() } let same = |a: u32, b: u32| a == b || !whole && small(a) == small(b); match t.windows(x.len()).position(|y| y.iter().zip(x).all(|(a, b)| same(a.n(), b.n()))) { Some(i) => p.add(i), None => std::ptr::null() } }
unsafe fn compare<T: Letter>(a: *const T, b: *const T, n: usize, whole: bool) -> i32 {
    let at = |p: *const T, i: usize| if p.is_null() { 0 } else { (*p.add(i)).n() };
    for i in 0..n { let (x, y) = (at(a, i), at(b, i)); let (p, q) = if whole { (x, y) } else { (small(x), small(y)) }; if p != q { return if p < q { -1 } else { 1 } } if x == 0 { break } }
    0
}
unsafe fn copied<T: Letter>(to: *mut T, t: *const T, n: i32) -> *mut T { if !to.is_null() && n > 0 { let v = all(t).to_vec(); put_most(&v, to, n as usize, true); } to }
unsafe fn added<T: Letter>(to: *mut T, t: *const T, room: usize) -> *mut T { if to.is_null() { return to } let n = all(to).len(); if n < room { let v = all(t).to_vec(); put_most(&v, to.add(n), room - n, true); } to }
unsafe fn doubled<T: Letter>(t: *const T) -> *mut T { let v = all(t); let p = k32::LocalAlloc(0, (v.len() + 1) * size_of::<T>()) as *mut T; put_most(v, p, v.len() + 1, true); p }
unsafe fn trimmed<T: Letter>(p: *mut T, set: *const T) -> i32 { let (t, s) = (all(p), all(set)); let on = |c: &T| s.contains(c); let a = t.iter().position(|c| !on(c)).unwrap_or(t.len()); let b = t.iter().rposition(|c| !on(c)).map_or(a, |i| i + 1); let yes = b - a != t.len(); let v = t[a..b].to_vec(); put_most(&v, p, v.len() + 1, true); yes as i32 }
unsafe fn span<T: Letter>(p: *const T, set: *const T, of: bool) -> i32 { let (t, s) = (all(p), all(set)); t.iter().position(|c| s.contains(c) != of).unwrap_or(t.len()) as i32 }
/// A number at the beginning. `hex`: "0x1f" counts too.
fn number(t: &str, hex: bool) -> Option<i64> {
    let t = t.trim_start_matches([' ', '\t', '\n', '\r']);
    let (down, r) = match t.strip_prefix('-') { Some(r) => (true, r), None => (false, t.strip_prefix('+').unwrap_or(t)) };
    if let Some(x) = r.strip_prefix("0x").or_else(|| r.strip_prefix("0X")).filter(|_| hex) { let n = x.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(x.len()); return u64::from_str_radix(&x[..n.min(16)], 16).ok().map(|v| v as i64) }
    let n = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
    let v = r[..n].bytes().fold(0i64, |v, c| v.wrapping_mul(10).wrapping_add((c - b'0') as i64));
    (n > 0).then_some(if down { v.wrapping_neg() } else { v })
}
/// 1.23 KB, 12.3 MB, 123 GB: three digits, and never more than it is.
fn size(n: i64) -> String {
    let n = n.max(0) as u64;
    if n < 1024 { return format!("{n} bytes") }
    let (mut k, mut i) = (1024u64, 0);
    while n / k >= 1000 && i < 5 { k *= 1024; i += 1; }
    let (a, hundredths) = (n / k, (n % k) as u128 * 100 / k as u128);
    let t = if a >= 100 { format!("{a}") } else if a >= 10 { format!("{a}.{}", hundredths / 10) } else { format!("{a}.{hundredths:02}") };
    format!("{t} {}", ["KB", "MB", "GB", "TB", "PB", "EB"][i])
}
/// As a person sorts names: numbers in them by how big they are.
fn by_eye(a: &[u32], b: &[u32]) -> i32 {
    let (mut i, mut j) = (0, 0);
    let digit = |v: &[u32], i: usize| v.get(i).is_some_and(|c| (48..58).contains(c));
    while i < a.len() && j < b.len() {
        if digit(a, i) && digit(b, j) {
            let run = |v: &[u32], i: &mut usize| { let s = *i; while digit(v, *i) { *i += 1; } let r = &v[s..*i]; let z = r.iter().take_while(|c| **c == 48).count().min(r.len() - 1); r[z..].to_vec() };
            let (x, y) = (run(a, &mut i), run(b, &mut j));
            match x.len().cmp(&y.len()).then(x.cmp(&y)) { std::cmp::Ordering::Equal => continue, o => return o as i32 }
        }
        let (x, y) = (small(a[i]), small(b[j]));
        // (signs come before letters, and digits between them)
        let rank = |c: u32| (if char::from_u32(c).is_some_and(char::is_alphabetic) { 2 } else if (48..58).contains(&c) { 1 } else { 0 }, c);
        if x != y { return if rank(x) < rank(y) { -1 } else { 1 } }
        i += 1;
        j += 1;
    }
    (a.len() - i > 0) as i32 - (b.len() - j > 0) as i32
}

// ---- addresses of the web
fn scheme(t: &str) -> Option<&str> { let n = t.find(':')?; (n > 1 && t[..n].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && t.as_bytes()[0].is_ascii_alphabetic()).then(|| &t[..n]) }
fn opened(t: &str) -> Vec<u8> { let b = t.as_bytes(); let (mut v, mut i) = (Vec::new(), 0); while i < b.len() { if b[i] == b'%' { if let Some(x) = t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { v.push(x); i += 3; continue } } v.push(b[i]); i += 1; } v }
fn escaped(t: &str, f: u32) -> String {
    let (only_spaces, percent, part, rest_too) = (f & 0x0400_0000 != 0, f & 0x1000 != 0, f & 0x2000 != 0, f & 0x0200_0000 == 0);
    let (mut out, mut after) = (String::new(), false);
    for c in t.chars() {
        if matches!(c, '?' | '#') && !part && rest_too && !only_spaces { after = true; }
        let it = if only_spaces { c == ' ' } else { !after && (c <= ' ' || c > '~' || "<>\"{}|\\^[]`".contains(c) || c == '%' && percent || part && "#?/;:@&=+$,".contains(c)) };
        if it { for b in c.to_string().bytes() { out.push_str(&format!("%{b:02X}")); } } else { out.push(c); }
    }
    out
}
fn from_file_url(t: &str) -> Option<String> {
    let r = t.get(..5).filter(|s| s.eq_ignore_ascii_case("file:")).map(|_| &t[5..])?;
    let r = String::from_utf8_lossy(&opened(r.split(['?', '#']).next()?)).replace('/', "\\");
    Some(if let Some(x) = r.strip_prefix("\\\\\\") { if x.as_bytes().get(1) == Some(&b':') || x.as_bytes().get(1) == Some(&b'|') { x.replacen('|', ":", 1) } else { format!("\\{x}") } } else if let Some(x) = r.strip_prefix("\\\\localhost\\") { x.into() } else { r })
}
/// A text given back the way these do: with its length, or the room it needs.
unsafe fn give(t: &str, to: *mut u16, n: *mut u32) -> i32 { let v = w(t); if n.is_null() || to.is_null() { return 0x8007_0057u32 as i32 } if v.len() as u32 >= *n { *n = v.len() as u32 + 1; return 0x8000_4003u32 as i32 } put(&v, to, v.len() + 1); *n = v.len() as u32; 0 }

// ---- colors by how dark and how strong they are (each 0 to 240)
fn hls(c: u32) -> [i32; 3] {
    let v = [c & 255, c >> 8 & 255, c >> 16 & 255].map(|x| x as i32);
    let (hi, lo) = (*v.iter().max().unwrap(), *v.iter().min().unwrap());
    let (sum, by) = (hi + lo, hi - lo);
    let l = (sum * 240 + 255) / 510;
    if by == 0 { return [160, l, 0] }
    let s = if l <= 120 { (by * 240 + sum / 2) / sum } else { (by * 240 + (510 - sum) / 2) / (510 - sum) };
    let d = v.map(|x| ((hi - x) * 40 + by / 2) / by);
    let h = if v[0] == hi { d[2] - d[1] } else if v[1] == hi { 80 + d[0] - d[2] } else { 160 + d[1] - d[0] };
    [h.rem_euclid(240), l, s]
}
fn rgb(h: i32, l: i32, s: i32) -> u32 {
    if s == 0 { let x = (l * 255 / 240).clamp(0, 255) as u32; return x | x << 8 | x << 16 }
    let b = if l <= 120 { (l * (240 + s) + 120) / 240 } else { l + s - (l * s + 120) / 240 };
    let a = 2 * l - b;
    let part = |h: i32| { let h = h.rem_euclid(240); let v = if h < 40 { a + ((b - a) * h + 20) / 40 } else if h < 120 { b } else if h < 160 { a + ((b - a) * (160 - h) + 20) / 40 } else { a }; ((v * 255 + 120) / 240).clamp(0, 255) as u32 };
    part(h + 80) | part(h) << 8 | part(h - 80) << 16
}

win! {
    fn PathFindExtensionW(p: *const u16) -> *const u16 { find_ext(p) }
    fn PathFindExtensionA(p: *const u8) -> *const u8 { find_ext(p) }
    fn PathFindFileNameW(p: *const u16) -> *const u16 { find_name(p) }
    fn PathFindFileNameA(p: *const u8) -> *const u8 { find_name(p) }
    fn PathRemoveFileSpecW(p: *mut u16) -> i32 { no_name(p) }
    fn PathRemoveFileSpecA(p: *mut u8) -> i32 { no_name(p) }
    fn PathCchRemoveFileSpec(p: *mut u16, n: usize) -> i32 { if no_name(p) != 0 { 0 } else { 1 } }
    fn PathStripPathW(p: *mut u16) { strip(p) }
    fn PathStripPathA(p: *mut u8) { strip(p) }
    fn PathStripToRootW(p: *mut u16) -> i32 { to_root(p) }
    fn PathStripToRootA(p: *mut u8) -> i32 { to_root(p) }
    fn PathSkipRootW(p: *const u16) -> *const u16 { if p.is_null() { return p } let t = said(p); let r = root(&t); if r == 0 { std::ptr::null() } else { p.add(w(&t[..r]).len()) } }
    fn PathAppendW(p: *mut u16, more: *const u16) -> i32 { append(p, more) }
    fn PathAppendA(p: *mut u8, more: *const u8) -> i32 { append(p, more) }
    fn PathCombineW(to: *mut u16, a: *const u16, b: *const u16) -> *mut u16 { combine(to, a, b) }
    fn PathCombineA(to: *mut u8, a: *const u8, b: *const u8) -> *mut u8 { combine(to, a, b) }
    fn PathCanonicalizeW(to: *mut u16, t: *const u16) -> i32 { cleaned(to, t) }
    fn PathCanonicalizeA(to: *mut u8, t: *const u8) -> i32 { cleaned(to, t) }
    fn PathRemoveExtensionW(p: *mut u16) { no_ext(p) }
    fn PathRemoveExtensionA(p: *mut u8) { no_ext(p) }
    fn PathRenameExtensionW(p: *mut u16, e: *const u16) -> i32 { new_ext(p, e) }
    fn PathRenameExtensionA(p: *mut u8, e: *const u8) -> i32 { new_ext(p, e) }
    fn PathAddExtensionW(p: *mut u16, e: *const u16) -> i32 { add_ext(p, e) }
    fn PathAddExtensionA(p: *mut u8, e: *const u8) -> i32 { add_ext(p, e) }
    fn PathAddBackslashW(p: *mut u16) -> *mut u16 { add_bar(p) }
    fn PathAddBackslashA(p: *mut u8) -> *mut u8 { add_bar(p) }
    fn PathRemoveBackslashW(p: *mut u16) -> *mut u16 { no_bar(p) }
    fn PathRemoveBackslashA(p: *mut u8) -> *mut u8 { no_bar(p) }
    fn PathQuoteSpacesW(p: *mut u16) -> i32 { quote(p) }
    fn PathQuoteSpacesA(p: *mut u8) -> i32 { quote(p) }
    fn PathUnquoteSpacesW(p: *mut u16) -> i32 { unquote(p) }
    fn PathUnquoteSpacesA(p: *mut u8) -> i32 { unquote(p) }
    fn PathRemoveBlanksW(p: *mut u16) { blanks(p) }
    fn PathRemoveBlanksA(p: *mut u8) { blanks(p) }
    fn PathRelativePathToW(to: *mut u16, a: *const u16, ka: u32, b: *const u16, kb: u32) -> i32 { relative(to, a, ka, b, kb) }
    fn PathRelativePathToA(to: *mut u8, a: *const u8, ka: u32, b: *const u8, kb: u32) -> i32 { relative(to, a, ka, b, kb) }
    fn PathCommonPrefixW(a: *const u16, b: *const u16, to: *mut u16) -> i32 { prefix(a, b, to) }
    fn PathCommonPrefixA(a: *const u8, b: *const u8, to: *mut u8) -> i32 { prefix(a, b, to) }
    fn PathIsPrefixW(a: *const u16, b: *const u16) -> i32 { is_prefix(a, b) }
    fn PathIsPrefixA(a: *const u8, b: *const u8) -> i32 { is_prefix(a, b) }
    fn PathIsSameRootW(a: *const u16, b: *const u16) -> i32 { let (a, b) = (said(a), said(b)); let r = root(&a); (r > 0 && r == root(&b) && a[..r].eq_ignore_ascii_case(&b[..r])) as i32 }
    fn PathGetArgsW(p: *const u16) -> *const u16 { if p.is_null() { p } else { p.add(args(all(p))) } }
    fn PathGetArgsA(p: *const u8) -> *const u8 { if p.is_null() { p } else { p.add(args(all(p))) } }
    fn PathRemoveArgsW(p: *mut u16) { let t = all(p); let n = args(t); if n < t.len() || n > 0 && is(t[n - 1].n(), ' ') { *p.add(n - 1) = 0; } }
    fn PathFindNextComponentW(p: *const u16) -> *const u16 { let t = all(p); if t.is_empty() { return std::ptr::null() } match t.iter().position(|c| is(c.n(), '\\')) { Some(i) => p.add(i + 1), None => p.add(t.len()) } }
    fn PathCompactPathExW(to: *mut u16, t: *const u16, most: u32, f: u32) -> i32 { if to.is_null() || most == 0 { return 0 } let v = w(&compact(&said(t), most as usize - 1)); put_most(&v, to, most as usize, true); 1 }
    fn PathCompactPathExA(to: *mut u8, t: *const u8, most: u32, f: u32) -> i32 { if to.is_null() || most == 0 { return 0 } let v = compact(&said(t), most as usize - 1).into_bytes(); put_most(&v, to, most as usize, true); 1 }
    fn PathCompactPathW(dc: usize, p: *mut u16, wide_as: u32) -> i32 { let f = crate::gdi::dc(dc).map_or(crate::gdi::GUI_FONT, |d| d.font); let t = crate::user::paint::dotted(&crate::gdi::font(f), &said(p), wide_as as i32, true); set(p, &t.replace('…', "...")) as i32 }
    fn PathIsUNCW(p: *const u16) -> i32 { let t = said(p); (t.starts_with("\\\\") && !t.starts_with("\\\\?\\") || t.starts_with("\\\\?\\UNC\\")) as i32 }
    fn PathIsUNCA(p: *const u8) -> i32 { said(p).starts_with("\\\\") as i32 }
    fn PathIsNetworkPathW(p: *const u16) -> i32 { let t = said(p); (t.starts_with("\\\\") && !t.starts_with("\\\\?\\")) as i32 }
    fn PathIsNetworkPathA(p: *const u8) -> i32 { said(p).starts_with("\\\\") as i32 }
    fn PathIsRootW(p: *const u16) -> i32 { let t = said(p); let r = root(&t); (r > 0 && r == t.len() && !(r == 2 && t.ends_with(':'))) as i32 }
    fn PathIsRootA(p: *const u8) -> i32 { let t = said(p); let r = root(&t); (r > 0 && r == t.len() && !(r == 2 && t.ends_with(':'))) as i32 }
    fn PathIsFileSpecW(p: *const u16) -> i32 { !said(p).contains(['\\', ':']) as i32 }
    fn PathIsFileSpecA(p: *const u8) -> i32 { !said(p).contains(['\\', ':']) as i32 }
    fn PathIsURLW(p: *const u16) -> i32 { scheme(&said(p)).is_some() as i32 }
    fn PathIsURLA(p: *const u8) -> i32 { scheme(&said(p)).is_some() as i32 }
    fn PathGetDriveNumberW(p: *const u16) -> i32 { let t = said(p); let b = t.as_bytes(); if b.len() > 1 && b[1] == b':' && b[0].is_ascii_alphabetic() { (b[0].to_ascii_uppercase() - b'A') as i32 } else { -1 } }
    fn PathGetDriveNumberA(p: *const u8) -> i32 { let t = said(p); let b = t.as_bytes(); if b.len() > 1 && b[1] == b':' && b[0].is_ascii_alphabetic() { (b[0].to_ascii_uppercase() - b'A') as i32 } else { -1 } }
    fn PathGetCharTypeW(c: u16) -> u32 { kind_of(c as u32) }
    fn PathGetCharTypeA(c: u8) -> u32 { kind_of(c as u32) }
    fn PathIsDirectoryW(p: *const u16) -> i32 { if path::real(&path::whole(&said(p))).is_dir() && !p.is_null() { 16 } else { 0 } }
    fn PathIsDirectoryA(p: *const u8) -> i32 { if path::real(&path::whole(&said(p))).is_dir() && !p.is_null() { 16 } else { 0 } }
    fn PathIsDirectoryEmptyW(p: *const u16) -> i32 { std::fs::read_dir(path::real(&path::whole(&said(p)))).is_ok_and(|mut d| d.next().is_none()) as i32 }
    fn PathMatchSpecW(p: *const u16, all: *const u16) -> i32 { fits_any(&said(p), &said(all)) as i32 }
    fn PathMatchSpecA(p: *const u8, all: *const u8) -> i32 { fits_any(&said(p), &said(all)) as i32 }
    fn PathMatchSpecExW(p: *const u16, all: *const u16, f: u32) -> i32 { !fits_any(&said(p), &said(all)) as i32 }
    fn PathUnExpandEnvStringsW(p: *const u16, to: *mut u16, n: u32) -> i32 { match with_name(&said(p)) { Some(t) => { let v = w(&t); if v.len() >= n as usize { return 0 } put(&v, to, n as usize); 1 } None => 0 } }
    fn PathIsContentTypeW(p: *const u16, t: *const u16) -> i32 {
        let p = all(p);
        let ext = String::from_utf16_lossy(&p[dot(p)..]);
        let Some((_, v, _)) = crate::registry::key_at(&format!("HKEY_CLASSES_ROOT\\{ext}")).filter(|_| ext.len() > 1) else { return 0 };
        v.iter().any(|x| x.0.eq_ignore_ascii_case("Content Type") && String::from_utf16_lossy(&x.2.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()).eq_ignore_ascii_case(&said(t))) as i32
    }
    fn PathCreateFromUrlW(t: *const u16, to: *mut u16, n: *mut u32, zero: u32) -> i32 { match from_file_url(&said(t)) { Some(p) => give(&p, to, n), None => 0x8007_0057u32 as i32 } }
    fn UrlCreateFromPathW(t: *const u16, to: *mut u16, n: *mut u32, zero: u32) -> i32 { let t = said(t); if scheme(&t).is_some() { return if give(&t, to, n) == 0 { 1 } else { 0x8000_4003u32 as i32 } } let p = escaped(&t.replace('\\', "/").replace('%', "%25"), 0x0200_0000).replace('#', "%23").replace('?', "%3F"); give(&if p.starts_with("//") { format!("file:{p}") } else { format!("file:///{p}") }, to, n) }
    fn UrlIsW(t: *const u16, k: u32) -> i32 { let t = said(t); let s = scheme(&t); match k { 0 | 4 => s.is_some(), 1 => s.is_some_and(|s| matches!(s.to_lowercase().as_str(), "mailto" | "about" | "javascript" | "data" | "news")), 3 => s.is_some_and(|s| s.eq_ignore_ascii_case("file")), 5 => t.ends_with('/'), 6 => t.contains('?'), _ => false } as i32 }
    fn UrlEscapeW(t: *const u16, to: *mut u16, n: *mut u32, f: u32) -> i32 { give(&escaped(&said(t), f), to, n) }
    fn UrlUnescapeW(t: *mut u16, to: *mut u16, n: *mut u32, f: u32) -> i32 { let v = String::from_utf8_lossy(&opened(&said(t))).into_owned(); if f & 0x0010_0000 != 0 { let v = w(&v); put(&v, t, v.len() + 1); return 0 } give(&v, to, n) }

    fn StrChrW(p: *const u16, c: u16) -> *const u16 { first(p, |x| x == c as u32) }
    fn StrChrA(p: *const u8, c: u16) -> *const u8 { first(p, |x| x == c as u32 & 255) }
    fn StrChrIW(p: *const u16, c: u16) -> *const u16 { first(p, |x| small(x) == small(c as u32)) }
    fn StrChrIA(p: *const u8, c: u16) -> *const u8 { first(p, |x| small(x) == small(c as u32 & 255)) }
    fn StrRChrW(p: *const u16, end: *const u16, c: u16) -> *const u16 { last_of(p, end, |x| x == c as u32) }
    fn StrRChrA(p: *const u8, end: *const u8, c: u16) -> *const u8 { last_of(p, end, |x| x == c as u32 & 255) }
    fn StrRChrIW(p: *const u16, end: *const u16, c: u16) -> *const u16 { last_of(p, end, |x| small(x) == small(c as u32)) }
    fn StrStrW(p: *const u16, t: *const u16) -> *const u16 { inside(p, t, true) }
    fn StrStrA(p: *const u8, t: *const u8) -> *const u8 { inside(p, t, true) }
    fn StrStrIW(p: *const u16, t: *const u16) -> *const u16 { inside(p, t, false) }
    fn StrStrIA(p: *const u8, t: *const u8) -> *const u8 { inside(p, t, false) }
    fn StrPBrkW(p: *const u16, set: *const u16) -> *const u16 { let s = all(set); first(p, |x| s.contains(&(x as u16))) }
    fn StrPBrkA(p: *const u8, set: *const u8) -> *const u8 { let s = all(set); first(p, |x| s.contains(&(x as u8))) }
    fn StrSpnW(p: *const u16, set: *const u16) -> i32 { span(p, set, true) }
    fn StrSpnA(p: *const u8, set: *const u8) -> i32 { span(p, set, true) }
    fn StrCSpnW(p: *const u16, set: *const u16) -> i32 { span(p, set, false) }
    fn StrCSpnA(p: *const u8, set: *const u8) -> i32 { span(p, set, false) }
    fn StrCmpW(a: *const u16, b: *const u16) -> i32 { compare(a, b, usize::MAX, true) }
    fn StrCmpIW(a: *const u16, b: *const u16) -> i32 { compare(a, b, usize::MAX, false) }
    fn StrCmpCW(a: *const u16, b: *const u16) -> i32 { compare(a, b, usize::MAX, true) }
    fn StrCmpICW(a: *const u16, b: *const u16) -> i32 { compare(a, b, usize::MAX, false) }
    fn StrCmpCA(a: *const u8, b: *const u8) -> i32 { compare(a, b, usize::MAX, true) }
    fn StrCmpICA(a: *const u8, b: *const u8) -> i32 { compare(a, b, usize::MAX, false) }
    fn StrCmpNW(a: *const u16, b: *const u16, n: i32) -> i32 { compare(a, b, n.max(0) as usize, true) }
    fn StrCmpNA(a: *const u8, b: *const u8, n: i32) -> i32 { compare(a, b, n.max(0) as usize, true) }
    fn StrCmpNIW(a: *const u16, b: *const u16, n: i32) -> i32 { compare(a, b, n.max(0) as usize, false) }
    fn StrCmpNIA(a: *const u8, b: *const u8, n: i32) -> i32 { compare(a, b, n.max(0) as usize, false) }
    fn StrIsIntlEqualW(whole: i32, a: *const u16, b: *const u16, n: i32) -> i32 { (compare(a, b, n.max(0) as usize, whole != 0) == 0) as i32 }
    fn ChrCmpIW(a: u16, b: u16) -> i32 { (small(a as u32) != small(b as u32)) as i32 }
    fn ChrCmpIA(a: u16, b: u16) -> i32 { (small(a as u32 & 255) != small(b as u32 & 255)) as i32 }
    fn StrCmpLogicalW(a: *const u16, b: *const u16) -> i32 { let v = |p: *const u16| all(p).iter().map(|c| *c as u32).collect::<Vec<_>>(); by_eye(&v(a), &v(b)) }
    fn StrCpyW(to: *mut u16, t: *const u16) -> *mut u16 { copied(to, t, i32::MAX) }
    fn StrCpyNW(to: *mut u16, t: *const u16, n: i32) -> *mut u16 { copied(to, t, n) }
    fn StrCatW(to: *mut u16, t: *const u16) -> *mut u16 { added(to, t, usize::MAX >> 2) }
    fn StrCatBuffW(to: *mut u16, t: *const u16, n: i32) -> *mut u16 { added(to, t, n.max(0) as usize) }
    fn StrCatBuffA(to: *mut u8, t: *const u8, n: i32) -> *mut u8 { added(to, t, n.max(0) as usize) }
    fn StrNCatW(to: *mut u16, t: *const u16, n: i32) -> *mut u16 { if to.is_null() { return to } let k = all(to).len(); copied(to.add(k), t, n); to }
    fn StrNCatA(to: *mut u8, t: *const u8, n: i32) -> *mut u8 { if to.is_null() { return to } let k = all(to).len(); copied(to.add(k), t, n); to }
    fn StrDupW(t: *const u16) -> *mut u16 { doubled(t) }
    fn StrDupA(t: *const u8) -> *mut u8 { doubled(t) }
    fn SHStrDupW(t: *const u16, out: *mut usize) -> i32 { if t.is_null() { *out = 0; return 0x8007_0057u32 as i32 } *out = crate::com::keep_text(&wide(t)); 0 }
    fn StrTrimW(p: *mut u16, set: *const u16) -> i32 { trimmed(p, set) }
    fn StrTrimA(p: *mut u8, set: *const u8) -> i32 { trimmed(p, set) }
    fn StrToIntW(p: *const u16) -> i32 { number(&said(p), false).unwrap_or(0) as i32 }
    fn StrToIntA(p: *const u8) -> i32 { number(&said(p), false).unwrap_or(0) as i32 }
    fn StrToIntExW(p: *const u16, f: u32, out: *mut i32) -> i32 { let v = number(&said(p), f & 1 != 0); *out = v.unwrap_or(0) as i32; v.is_some() as i32 }
    fn StrToIntExA(p: *const u8, f: u32, out: *mut i32) -> i32 { let v = number(&said(p), f & 1 != 0); *out = v.unwrap_or(0) as i32; v.is_some() as i32 }
    fn StrToInt64ExW(p: *const u16, f: u32, out: *mut i64) -> i32 { let v = number(&said(p), f & 1 != 0); *out = v.unwrap_or(0); v.is_some() as i32 }
    fn StrFormatByteSizeW(n: i64, to: *mut u16, room: u32) -> *mut u16 { put_most(&w(&size(n)), to, room as usize, true); to }
    fn StrFormatByteSize64A(n: i64, to: *mut u8, room: u32) -> *mut u8 { put_most(size(n).as_bytes(), to, room as usize, true); to }
    fn StrFormatByteSizeA(n: u32, to: *mut u8, room: u32) -> *mut u8 { put_most(size(n as i64).as_bytes(), to, room as usize, true); to }
    fn StrFormatKBSizeW(n: i64, to: *mut u16, room: u32) -> *mut u16 { let k = ((n.max(0) + 1023) / 1024).to_string(); let mut t = String::new(); for (i, c) in k.chars().enumerate() { if i > 0 && (k.len() - i) % 3 == 0 { t.push(','); } t.push(c); } put_most(&w(&(t + " KB")), to, room as usize, true); to }
    // STRRET: what kind 0, and then (on a place for an address) a text of its own, where one is in the list of ids, or the letters themselves
    fn StrRetToBufW(r: *mut u8, ids: usize, to: *mut u16, n: u32) -> i32 {
        let at = r.add(crate::com::long());
        match *(r as *const u32) {
            0 => { let p = crate::com::word(at as usize); put_most(&w(&wide(p as _)), to, n as usize, true); crate::com::CoTaskMemFree(p); }
            1 => { put_most(&w(&narrow((ids + *(at as *const u32) as usize) as _)), to, n as usize, true); }
            _ => { put_most(&w(&narrow(at)), to, n as usize, true); }
        }
        0
    }
    fn ColorRGBToHLS(c: u32, h: *mut u16, l: *mut u16, s: *mut u16) { let v = hls(c); *h = v[0] as u16; *l = v[1] as u16; *s = v[2] as u16; }
    fn ColorHLSToRGB(h: u16, l: u16, s: u16) -> u32 { rgb(h as i32, l as i32, s as i32) }
    fn ColorAdjustLuma(c: u32, by: i32, scaled: i32) -> u32 { if by == 0 { return c } let [h, l, s] = hls(c); let l2 = if scaled == 0 { l + by * 240 / 1000 } else if by > 0 { l + (240 - l) * by / 1000 } else { l * (1000 + by) / 1000 }; rgb(h, l2.clamp(0, 240), s) }
    // (finishing names in a field while they're typed isn't here; the field works without)
    fn SHAutoComplete(h: usize, f: u32) -> i32 { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_taken_apart_as_their_pages_say() {
        assert_eq!(["C:\\a\\b.txt", "C:\\a.b\\c", "a. b", "x.tar.gz", "C:\\"].map(|t| { let v = w(t); let n = dot(&v); String::from_utf16_lossy(&v[n..]) }), [".txt", "", "", ".gz", ""]);
        assert_eq!(["C:\\a\\b.txt", "C:\\path\\", "C:\\", "C:x", "x"].map(|t| { let v = w(t); let n = last(&v); String::from_utf16_lossy(&v[n..]) }), ["b.txt", "path\\", "C:\\", "x", "x"]);
        assert_eq!(["C:\\TEST\\sample.txt", "C:\\TEST", "C:\\", "\\\\pc\\all\\x", "x"].map(folder), [Some("C:\\TEST"), Some("C:\\"), None, Some("\\\\pc\\all"), Some("")]);
        assert_eq!(["A:\\name_1\\.\\name_2\\..\\name_3", "A:\\..\\x", "..", "C:\\a\\", "\\\\pc\\all\\.\\b"].map(clean), ["A:\\name_1\\name_3", "A:\\x", "\\", "C:\\a\\", "\\\\pc\\all\\b"]);
        assert_eq!([joined("C:\\a\\", "b.txt"), joined("C:\\a", "D:\\x"), joined("C:\\a\\b", "\\x"), joined("C:\\a", "..\\b"), joined("", "b")], ["C:\\a\\b.txt", "D:\\x", "C:\\x", "C:\\b", "b"]);
        assert_eq!([common("C:\\win\\desktop\\temp.txt", "c:\\win\\tray\\sample.txt"), common("C:\\a", "C:\\b"), common("C:\\a", "D:\\a"), common("C:\\ab", "C:\\abc")], [6, 3, 0, 3]);
        assert_eq!([from_to("c:\\a\\b\\path", false, "c:\\a\\x\\y\\file", false), from_to("C:\\a", true, "C:\\a\\b.txt", false), from_to("C:\\a", true, "D:\\a", true)], [Some("..\\x\\y\\file".into()), Some(".\\b.txt".into()), None]);
        assert_eq!([compact("C:\\some\\long\\folder\\file.txt", 20), compact("short", 20), compact("C:\\a\\averyverylongname.txt", 14)], ["C:\\some\\...\\file.txt", "short", "...\\averyve..."]);
        assert!(fits_any("C:\\x\\a.TXT", "*.c; *.txt") && !fits_any("a.txt", "*.c;*.h"));
    }

    #[test]
    fn texts_sizes_and_addresses() {
        assert_eq!([size(532), size(1340), size(23506), size(2_400_016), size(2_400_000_000)], ["532 bytes", "1.30 KB", "22.9 KB", "2.28 MB", "2.23 GB"]);
        let v = |t: &str| t.chars().map(|c| c as u32).collect::<Vec<_>>();
        assert_eq!([by_eye(&v("a2"), &v("A10")), by_eye(&v("a10"), &v("a2")), by_eye(&v("x007"), &v("x7")), by_eye(&v("a"), &v("ab"))], [-1, 1, 0, -1]);
        assert_eq!([number("  -12x", false), number("0x1F", true), number("0x1F", false), number("x", true)], [Some(-12), Some(31), Some(0), None]);
        assert_eq!([escaped("http://a b/é?c d", 0), escaped("a%b c", 0x0400_0000), escaped("a%b", 0x1000)], ["http://a%20b/%C3%A9?c d", "a%b%20c", "a%25b"]);
        assert_eq!([from_file_url("file:///C:/a%20b/c.txt"), from_file_url("http://x")], [Some("C:\\a b\\c.txt".into()), None]);
        for c in [0x000000, 0xffffff, 0x0000ff, 0x00ff00, 0xff0000, 0x336699, 0x808080] { let [h, l, s] = hls(c); let r = rgb(h, l, s); for k in [0, 8, 16] { assert!(((r >> k & 255) as i32 - (c >> k & 255) as i32).abs() < 4, "{c:x} {r:x}"); } }
    }
}
