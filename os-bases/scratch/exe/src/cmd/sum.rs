//! `set /a`: sums with whole numbers of 32 bits.

pub const BY_ZERO: u32 = 1_073_750_993;
const ODD: u32 = 1_073_750_988;
pub struct Sum<'a> { c: Vec<char>, i: usize, get: &'a dyn Fn(&str) -> Option<String>, set: &'a mut dyn FnMut(&str, i32) }

pub fn number(t: &str) -> Option<i32> {
    let (minus, t) = match t.strip_prefix('-') { Some(t) => (true, t), None => (false, t.strip_prefix('+').unwrap_or(t)) };
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) { i64::from_str_radix(h, 16) } else if t.len() > 1 && t.starts_with('0') { i64::from_str_radix(t, 8) } else { t.parse() }.ok()?;
    if v > u32::MAX as i64 { return None }
    Some(if minus { (v as i32).wrapping_neg() } else { v as i32 })
}

pub fn done(t: &str, get: &dyn Fn(&str) -> Option<String>, set: &mut dyn FnMut(&str, i32)) -> Result<i32, (u32, &'static str)> {
    let mut s = Sum { c: t.chars().filter(|c| *c != '"').collect(), i: 0, get, set };
    let v = s.all()?;
    s.gap();
    if s.i < s.c.len() { return Err((ODD, "Missing operator.")) }
    Ok(v)
}
type R = Result<i32, (u32, &'static str)>;
impl Sum<'_> {
    fn known(&self, n: &str) -> i32 { (self.get)(n).and_then(|v| number(v.trim())).unwrap_or(0) }
    fn gap(&mut self) { while self.c.get(self.i).is_some_and(|c| c.is_whitespace()) { self.i += 1; } }
    fn next(&mut self, t: &str) -> bool { self.gap(); let t: Vec<char> = t.chars().collect(); let yes = self.c[self.i.min(self.c.len())..].starts_with(&t); if yes { self.i += t.len(); } yes }
    fn all(&mut self) -> R { let mut v = self.give()?; while self.next(",") { v = self.give()?; } Ok(v) }
    fn word(&mut self) -> String { self.gap(); let w: String = self.c[self.i.min(self.c.len())..].iter().take_while(|c| !c.is_whitespace() && !"()!~*/%+-<>&^|=,".contains(**c)).collect(); self.i += w.chars().count(); w }
    fn give(&mut self) -> R {
        let from = self.i;
        let w = self.word();
        if !w.is_empty() && !w.starts_with(|c: char| c.is_ascii_digit()) {
            for op in ["=", "*=", "/=", "%=", "+=", "-=", "&=", "^=", "|=", "<<=", ">>="] {
                if self.next(op) {
                    let b = self.give()?;
                    let v = if op == "=" { b } else { two(&op[..op.len() - 1], self.known(&w), b)? };
                    (self.set)(&w, v);
                    return Ok(v)
                }
            }
        }
        self.i = from;
        self.level(0)
    }
    fn level(&mut self, n: usize) -> R {
        const ALL: [&[&str]; 6] = [&["|"], &["^"], &["&"], &["<<", ">>"], &["+", "-"], &["*", "/", "%"]];
        if n == ALL.len() { return self.single() }
        let mut v = self.level(n + 1)?;
        while let Some(op) = ALL[n].iter().find(|o| self.next(o)) { let b = self.level(n + 1)?; v = two(op, v, b)?; }
        Ok(v)
    }
    fn single(&mut self) -> R {
        if self.next("-") { return Ok(self.single()?.wrapping_neg()) }
        if self.next("+") { return self.single() }
        if self.next("~") { return Ok(!self.single()?) }
        if self.next("!") { return Ok((self.single()? == 0) as i32) }
        if self.next("(") { let v = self.all()?; return if self.next(")") { Ok(v) } else { Err((ODD, "Unbalanced parenthesis.")) } }
        let w = self.word();
        if w.is_empty() { return Err((ODD + 1, "Missing operand.")) }
        if w.starts_with(|c: char| c.is_ascii_digit()) { return number(&w).ok_or((ODD + 3, "Invalid number.  Numeric constants are either decimal (17),\r\nhexadecimal (0x11), or octal (021).")) }
        Ok(self.known(&w))
    }
}
fn two(op: &str, a: i32, b: i32) -> R { Ok(match op { "|" => a | b, "^" => a ^ b, "&" => a & b, "<<" => a.checked_shl(b as u32).unwrap_or(0), ">>" => a.checked_shr(b as u32).unwrap_or(if a < 0 { -1 } else { 0 }), "+" => a.wrapping_add(b), "-" => a.wrapping_sub(b), "*" => a.wrapping_mul(b), _ if b == 0 => return Err((BY_ZERO, "Divide by zero error.")), "/" => a.wrapping_div(b), _ => a.wrapping_rem(b) }) }

#[cfg(test)]
mod tests {
    #[test]
    fn sums() {
        let mut had = Vec::new();
        let mut of = |t: &str| super::done(t, &|n| (n == "five").then(|| " 5".into()), &mut |n, v| had.push((n.to_string(), v))).map_err(|e| e.0);
        for (t, v) in [("1+2*3", 7), ("(1+2)*3", 9), ("7/2, 7 % 4", 3), ("-5 / 2", -2), ("1<<4|1", 17), ("0x10+010", 24), ("!0+~0", 0), ("6&3^1", 3), ("2147483647+1", i32::MIN), ("\"five - -5\"", 10)] { assert_eq!(of(t), Ok(v), "{t}"); }
        assert_eq!(of("a=b=4, c=a_not_there+1"), Ok(1));
        assert!(of("1/0") == Err(super::BY_ZERO) && of("1+").is_err() && of("(1").is_err() && of("08").is_err());
        assert_eq!(had, [("b".to_string(), 4), ("a".into(), 4), ("c".into(), 1)]);
    }
}
