//! printf, the Windows way: %I64d, %S, a `long` of 4 bytes, and every argument in 8.

fn number(f: &[u16], i: &mut usize) -> Option<i32> { let s = *i; let mut n = 0i32; while *i < f.len() && (48..58).contains(&f[*i]) { n = n.saturating_mul(10).saturating_add(f[*i] as i32 - 48); *i += 1; } (*i > s).then_some(n) }

/// `wide_ones`: for wprintf, where %s is a wide text and %S isn't. Gives UTF-8.
pub unsafe fn format(f: &[u16], mut args: *const u64, wide_ones: bool) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // (a 32 bit program's arguments are 4 bytes each, and 8 only when what's in them is)
    let old = crate::old::on();
    let mut next = |big: bool| {
        if !old { let v = *args; args = args.add(1); return v }
        let v = if big { args.read_unaligned() } else { *(args as *const u32) as u64 };
        args = (args as *const u32).add(1 + big as usize) as _;
        v
    };
    let (mut i, mut plain) = (0, 0);
    let text = |t: &[u16]| String::from_utf16_lossy(t).into_bytes();
    while i < f.len() {
        if f[i] != b'%' as u16 { i += 1; continue }
        out.extend(text(&f[plain..i]));
        i += 1;
        let (mut left, mut plus, mut blank, mut other, mut zero) = (false, false, false, false, false);
        while i < f.len() { match f[i] as u8 { b'-' => left = true, b'+' => plus = true, b' ' => blank = true, b'#' => other = true, b'0' => zero = true, b'\'' => {} _ => break } i += 1; }
        let mut width = if f.get(i) == Some(&(b'*' as u16)) { i += 1; next(false) as i32 } else { number(f, &mut i).unwrap_or(0) };
        if width < 0 { left = true; width = width.saturating_neg(); }
        let mut precision = None;
        if f.get(i) == Some(&(b'.' as u16)) { i += 1; precision = if f.get(i) == Some(&(b'*' as u16)) { i += 1; Some(next(false) as i32).filter(|p| *p >= 0) } else { Some(number(f, &mut i).unwrap_or(0)) }; }
        let rest: String = f[i..].iter().take(3).map(|c| *c as u8 as char).collect();
        let (size, skip) = if rest.starts_with("I64") || rest.starts_with("ll") { (8, if rest.starts_with('I') { 3 } else { 2 }) } else if rest.starts_with("I32") { (4, 3) } else if rest.starts_with("hh") { (1, 2) } else if rest.starts_with('h') { (2, 1) } else if rest.starts_with(['z', 't', 'I']) { (if old { 4 } else { 8 }, 1) } else if rest.starts_with('j') { (8, 1) } else if rest.starts_with(['l', 'w']) { (3, 1) } else if rest.starts_with('L') { (0, 1) } else { (0, 0) };
        i += skip;
        let Some(kind) = f.get(i).map(|c| *c as u8) else { plain = i; break };
        i += 1;
        plain = i;
        let mut body: Vec<u8>;
        let mut sign = String::new();
        let mut digits = false;
        match kind {
            b'%' => { out.push(b'%'); continue }
            b'd' | b'i' => {
                let v = next(size == 8);
                let v = match size { 8 => v as i64, 2 => v as i16 as i64, 1 => v as i8 as i64, _ => v as i32 as i64 };
                sign = if v < 0 { "-" } else if plus { "+" } else if blank { " " } else { "" }.into();
                body = if v == 0 && precision == Some(0) { Vec::new() } else { v.unsigned_abs().to_string().into_bytes() };
                digits = true;
            }
            b'u' | b'x' | b'X' | b'o' | b'p' => {
                let v = next(size == 8);
                let v = match size { 8 => v, 2 => v as u16 as u64, 1 => v as u8 as u64, _ if kind == b'p' => v, _ => v as u32 as u64 };
                if kind == b'p' { precision = Some(if old { 8 } else { 16 }); }
                body = match kind { b'u' => v.to_string(), b'x' => format!("{v:x}"), b'o' => format!("{v:o}"), _ => format!("{v:X}") }.into_bytes();
                if v == 0 && precision == Some(0) { body.clear(); }
                if other && v != 0 { match kind { b'x' => sign = "0x".into(), b'X' => sign = "0X".into(), b'o' => body.insert(0, b'0'), _ => {} } }
                digits = true;
            }
            b'c' | b'C' => {
                let v = next(false);
                let w = (kind == b'c') == wide_ones || size == 3;
                body = if w && size != 2 { text(&[v as u16]) } else { vec![v as u8] };
            }
            b's' | b'S' => {
                let p = next(false);
                let w = size == 3 || (size != 2 && (kind == b's') == wide_ones);
                let most = precision.map_or(usize::MAX, |p| p as usize);
                body = if p == 0 { b"(null)"[..most.min(6)].to_vec() } else if w {
                    let (p, mut n) = (p as *const u16, 0);
                    while n < most && *p.add(n) != 0 { n += 1; }
                    text(std::slice::from_raw_parts(p, n))
                } else {
                    let (p, mut n) = (p as *const u8, 0);
                    while n < most && *p.add(n) != 0 { n += 1; }
                    std::slice::from_raw_parts(p, n).to_vec()
                };
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let v = f64::from_bits(next(true));
                sign = if v.is_sign_negative() { "-" } else if plus { "+" } else if blank { " " } else { "" }.into();
                let how = format!("%{}.*{}\0", if other { "#" } else { "" }, kind as char);
                let mut b = [0u8; 512];
                let n = libc::snprintf(b.as_mut_ptr() as _, b.len(), how.as_ptr() as _, precision.unwrap_or(if matches!(kind, b'a' | b'A') { -1 } else { 6 }), v.abs());
                body = b[..(n.max(0) as usize).min(b.len() - 1)].to_vec();
                if !v.is_finite() { zero = false; }
                precision = None;
            }
            b'n' => { *(next(false) as *mut i32) = out.len() as i32; continue }
            _ => { out.push(kind); continue }
        }
        if digits && let_zero(precision, body.len()) > 0 { let n = let_zero(precision, body.len()); body.splice(0..0, std::iter::repeat_n(b'0', n)); }
        if digits && precision.is_some() { zero = false; }
        let has = sign.len() + if digits || matches!(kind, b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A') { body.len() } else if wide_ones { String::from_utf8_lossy(&body).encode_utf16().count() } else { body.len() };
        let pad = (width as usize).saturating_sub(has);
        if !left && !zero { out.extend(std::iter::repeat_n(b' ', pad)); }
        out.extend(sign.bytes());
        if !left && zero { out.extend(std::iter::repeat_n(b'0', pad)); }
        out.extend(body);
        if left { out.extend(std::iter::repeat_n(b' ', pad)); }
    }
    if plain < f.len() && plain <= i { out.extend(text(&f[plain..])); }
    out
}
fn let_zero(p: Option<i32>, n: usize) -> usize { p.map_or(0, |p| (p as usize).saturating_sub(n)) }

/// A way of reading (scanf) for Linux's own: Windows' `long` is 4 bytes there.
pub fn reads(f: &str) -> String { f.replace("I64", "ll").replace("I32", "").replace("%ld", "%d").replace("%lu", "%u").replace("%lx", "%x").replace("%li", "%i") }

#[cfg(test)]
mod tests {
    use super::*;

    fn p(f: &str, a: &[u64]) -> String { let mut a = a.to_vec(); a.push(0); unsafe { String::from_utf8(format(&f.encode_utf16().collect::<Vec<_>>(), a.as_ptr(), false)).unwrap() } }

    #[test]
    fn as_windows_prints_it() {
        let d = f64::to_bits;
        for (f, a, said) in [("a%%b", vec![], "a%b"), ("%d %5d|%-5d|%05d", vec![-3i64 as u64, 42, 42, -42i64 as u64], "-3    42|42   |-0042"), ("%ld %I64d %lld", vec![u32::MAX as u64, u64::MAX, 1 << 40], "-1 -1 1099511627776"), ("%x %#X %o %hhu", vec![255, 255, 8, 511], "ff 0XFF 10 255"), ("%.3d|%+d|% d|%.0d|", vec![7, 7, 7, 0], "007|+7| 7||"), ("%p", vec![0x1234], "0000000000001234"), ("%f %.2e %g %08.3f", vec![d(1.5), d(12345.678), d(0.0001), d(-3.14159)], "1.500000 1.23e+04 0.0001 -003.142"), ("%*d|%-*d|%.*f", vec![4, 1, 4, 1, 1, d(2.25)], "   1|1   |2.2"), ("%c%c", vec![65, 66], "AB"), ("end %", vec![], "end ")] {
            assert_eq!(p(f, &a), said, "{f}");
        }
        let t = c"text";
        assert_eq!(p("[%s] [%6s] [%-6s] [%.2s] %s", &[t.as_ptr() as u64, t.as_ptr() as u64, t.as_ptr() as u64, t.as_ptr() as u64, 0]), "[text] [  text] [text  ] [te] (null)");
        let w: Vec<u16> = "é\0".encode_utf16().collect();
        assert_eq!(p("%S %ls", &[w.as_ptr() as u64, w.as_ptr() as u64]), "é é");
    }
}
