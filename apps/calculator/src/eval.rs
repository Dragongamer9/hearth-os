//! Expression evaluation with GNOME Calculator's conventions: × ÷ − symbols,
//! implicit multiplication, postfix % and !, right-associative powers,
//! √ and superscript exponents, and an angle unit for trigonometry.

use std::f64::consts::{E, PI};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Angle {
    Degrees,
    Radians,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
}

pub fn normalize(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '*' | '·' => '×',
            '/' => '÷',
            '-' => '−',
            ',' => '.',
            c => c,
        })
        .collect()
}

fn superscript_digit(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        _ => return None,
    })
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || c == '.' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            // Scientific notation: 1.5e3
            if i + 1 < chars.len() && chars[i] == 'e' && (chars[i + 1].is_ascii_digit() || chars[i + 1] == '−') {
                i += 1;
                if chars[i] == '−' {
                    i += 1;
                }
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let text: String = chars[start..i].iter().map(|&c| if c == '−' { '-' } else { c }).collect();
            out.push(Tok::Num(text.parse().map_err(|_| "Malformed number".to_string())?));
            continue;
        }
        if superscript_digit(c).is_some() || c == '⁻' {
            // x² → x ^ 2
            let mut exp = String::new();
            if c == '⁻' {
                exp.push('-');
                i += 1;
            }
            while i < chars.len() {
                match superscript_digit(chars[i]) {
                    Some(d) => exp.push(d),
                    None => break,
                }
                i += 1;
            }
            out.push(Tok::Op('^'));
            out.push(Tok::Num(exp.parse().map_err(|_| "Malformed exponent".to_string())?));
            continue;
        }
        if c.is_alphabetic() || c == 'π' {
            let start = i;
            if c == 'π' {
                i += 1;
            } else {
                while i < chars.len() && chars[i].is_alphabetic() && chars[i] != 'π' {
                    i += 1;
                }
            }
            out.push(Tok::Ident(chars[start..i].iter().collect()));
            continue;
        }
        match c {
            '+' | '−' | '×' | '÷' | '^' | '%' | '!' | '√' | '∛' => out.push(Tok::Op(c)),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            _ => return Err(format!("Unknown symbol “{c}”")),
        }
        i += 1;
    }
    Ok(out)
}

struct Parser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    angle: Angle,
    ans: f64,
    _src: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    // expr := term (('+'|'−') term)*
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(Tok::Op('+')) => {
                    self.next();
                    let rhs = self.term_with_percent(v)?;
                    v += rhs;
                }
                Some(Tok::Op('−')) => {
                    self.next();
                    let rhs = self.term_with_percent(v)?;
                    v -= rhs;
                }
                _ => return Ok(v),
            }
        }
    }

    /// GNOME semantics: in `a + b%` the percentage is of `a`.
    fn term_with_percent(&mut self, base: f64) -> Result<f64, String> {
        let start = self.pos;
        let v = self.term()?;
        if self.pos > start && matches!(self.toks.get(self.pos - 1), Some(Tok::Op('%'))) && self.pos - start == 2 {
            return Ok(base * v);
        }
        Ok(v)
    }

    // term := factor (('×'|'÷'|implicit) factor)*
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op('×')) => {
                    self.next();
                    v *= self.unary()?;
                }
                Some(Tok::Op('÷')) => {
                    self.next();
                    let d = self.unary()?;
                    if d == 0.0 {
                        return Err("Division by zero is undefined".into());
                    }
                    v /= d;
                }
                // Implicit multiplication: 2π, 3(4), (1)(2), 2√9
                Some(Tok::Num(_) | Tok::Ident(_) | Tok::LParen | Tok::Op('√' | '∛')) => {
                    v *= self.unary()?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some(Tok::Op('−')) => {
                self.next();
                Ok(-self.unary()?)
            }
            Some(Tok::Op('+')) => {
                self.next();
                self.unary()
            }
            Some(Tok::Op('√')) => {
                self.next();
                let v = self.unary()?;
                if v < 0.0 {
                    return Err("Square root of a negative number is undefined".into());
                }
                Ok(v.sqrt())
            }
            Some(Tok::Op('∛')) => {
                self.next();
                Ok(self.unary()?.cbrt())
            }
            _ => self.power(),
        }
    }

    // power := postfix ('^' unary)?   (right associative)
    fn power(&mut self) -> Result<f64, String> {
        let base = self.postfix()?;
        if matches!(self.peek(), Some(Tok::Op('^'))) {
            self.next();
            let exp = self.unary()?;
            return Ok(base.powf(exp));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Result<f64, String> {
        let mut v = self.atom()?;
        loop {
            match self.peek() {
                Some(Tok::Op('%')) => {
                    self.next();
                    v /= 100.0;
                }
                Some(Tok::Op('!')) => {
                    self.next();
                    v = factorial(v)?;
                }
                _ => return Ok(v),
            }
        }
    }

    fn to_rad(&self, v: f64) -> f64 {
        match self.angle {
            Angle::Degrees => v.to_radians(),
            Angle::Radians => v,
        }
    }

    fn from_rad(&self, v: f64) -> f64 {
        match self.angle {
            Angle::Degrees => v.to_degrees(),
            Angle::Radians => v,
        }
    }

    fn atom(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(n),
            Some(Tok::LParen) => {
                let v = self.expr()?;
                // Like GNOME, a missing closing bracket at the end is fine.
                if matches!(self.peek(), Some(Tok::RParen)) {
                    self.next();
                }
                Ok(v)
            }
            Some(Tok::Ident(name)) => {
                match name.as_str() {
                    "π" | "pi" => return Ok(PI),
                    "e" => return Ok(E),
                    "Ans" | "ans" => return Ok(self.ans),
                    _ => {}
                }
                let arg = self.unary()?;
                let r = match name.as_str() {
                    "sin" => self.to_rad(arg).sin(),
                    "cos" => self.to_rad(arg).cos(),
                    "tan" => {
                        let r = self.to_rad(arg);
                        if (r / (PI / 2.0)).fract().abs() < 1e-12 && (r / (PI / 2.0)).round() as i64 % 2 != 0 {
                            return Err("Tangent is undefined for angles that are multiples of π/2".into());
                        }
                        r.tan()
                    }
                    "asin" => self.from_rad(arg.asin()),
                    "acos" => self.from_rad(arg.acos()),
                    "atan" => self.from_rad(arg.atan()),
                    "sinh" => arg.sinh(),
                    "cosh" => arg.cosh(),
                    "tanh" => arg.tanh(),
                    "ln" => {
                        if arg <= 0.0 {
                            return Err("Logarithm of zero or a negative number is undefined".into());
                        }
                        arg.ln()
                    }
                    "log" => {
                        if arg <= 0.0 {
                            return Err("Logarithm of zero or a negative number is undefined".into());
                        }
                        arg.log10()
                    }
                    "abs" => arg.abs(),
                    "sqrt" => arg.sqrt(),
                    "cbrt" => arg.cbrt(),
                    "round" => arg.round(),
                    "floor" => arg.floor(),
                    "ceil" => arg.ceil(),
                    "int" => arg.trunc(),
                    "frac" => arg.fract(),
                    _ => return Err(format!("Unknown function “{name}”")),
                };
                Ok(r)
            }
            Some(Tok::RParen) => Err("Unexpected closing bracket".into()),
            Some(Tok::Op(c)) => Err(format!("Unexpected “{c}”")),
            None => Err("Incomplete expression".into()),
        }
    }
}

fn factorial(v: f64) -> Result<f64, String> {
    if v < 0.0 || v.fract() != 0.0 {
        return Err("Factorial is only defined for non-negative whole numbers".into());
    }
    if v > 170.0 {
        return Err("Result is too large".into());
    }
    Ok((1..=v as u64).fold(1.0, |acc, n| acc * n as f64))
}

pub fn evaluate(src: &str, angle: Angle, ans: f64) -> Result<f64, String> {
    let src = normalize(src);
    let toks = lex(&src)?;
    if toks.is_empty() {
        return Err("Empty".into());
    }
    let mut p = Parser {
        toks,
        pos: 0,
        angle,
        ans,
        _src: &src,
    };
    let v = p.expr()?;
    if p.pos < p.toks.len() {
        return Err("Malformed expression".into());
    }
    if !v.is_finite() {
        return Err(if v.is_nan() { "Result is undefined".into() } else { "Result is too large".into() });
    }
    Ok(v)
}

/// Formats like GNOME: up to 12 significant digits, no trailing zeros,
/// thousands separators, scientific notation for very large/small values.
pub fn format(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-9..1e15).contains(&a) {
        let s = format!("{v:.9e}");
        let (m, e) = s.split_once('e').unwrap();
        let m = m.trim_end_matches('0').trim_end_matches('.');
        return format!("{}×10{}", m.replace('-', "−"), superscript(e));
    }
    let digits = 12 - (a.log10().floor() as i32 + 1).max(0);
    let mut s = format!("{:.*}", digits.clamp(0, 12) as usize, v);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (s.clone(), None),
    };
    let neg = int.starts_with('-');
    let int = int.trim_start_matches('-');
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let mut out = if neg { format!("−{grouped}") } else { grouped };
    if let Some(f) = frac {
        out.push('.');
        out.push_str(&f);
    }
    out
}

/// Adds thousands separators to every number in an expression as typed,
/// leaving decimals, exponents and everything else alone. Display only.
pub fn group_numbers(expr: &str) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::with_capacity(expr.len() + expr.len() / 3);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Digits right after a '.' or an exponent 'e' are not an integer part.
        let after_point = i > 0 && matches!(chars[i - 1], '.' | 'e' | 'E');
        if c.is_ascii_digit() && !after_point {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let run = &chars[start..i];
            for (k, d) in run.iter().enumerate() {
                if k > 0 && (run.len() - k) % 3 == 0 {
                    out.push(',');
                }
                out.push(*d);
            }
            // Copy a fractional part through untouched.
            if i < chars.len() && chars[i] == '.' {
                out.push('.');
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    out.push(chars[i]);
                    i += 1;
                }
            }
            continue;
        }
        out.push(c);
        i += 1;
        if c == '.' {
            while i < chars.len() && chars[i].is_ascii_digit() {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

fn superscript(e: &str) -> String {
    e.chars()
        .map(|c| match c {
            '-' => '⁻',
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> f64 {
        evaluate(s, Angle::Degrees, 0.0).unwrap()
    }

    #[test]
    fn precedence_and_implicit_multiplication() {
        assert_eq!(ev("2+3×4"), 14.0);
        assert_eq!(ev("2^3^2"), 512.0);
        assert_eq!(ev("−2^2"), -4.0);
        assert_eq!(ev("3(4+1)"), 15.0);
        assert!((ev("2π") - 2.0 * PI).abs() < 1e-12);
        assert_eq!(ev("5²"), 25.0);
        assert_eq!(ev("√16+1"), 5.0);
    }

    #[test]
    fn percent_and_factorial() {
        assert_eq!(ev("200+10%"), 220.0);
        assert_eq!(ev("50%"), 0.5);
        assert_eq!(ev("5!"), 120.0);
    }

    #[test]
    fn trig_in_degrees() {
        assert!((ev("sin 30") - 0.5).abs() < 1e-12);
        assert!(evaluate("tan 90", Angle::Degrees, 0.0).is_err());
    }

    #[test]
    fn grouping_typed_numbers() {
        assert_eq!(group_numbers("1234567"), "1,234,567");
        assert_eq!(group_numbers("12345.6789+1000"), "12,345.6789+1,000");
        assert_eq!(group_numbers("0.12345"), "0.12345");
        assert_eq!(group_numbers("2e10×999"), "2e10×999");
        assert_eq!(group_numbers("sin(90000)"), "sin(90,000)");
        assert_eq!(group_numbers(".5"), ".5");
    }

    #[test]
    fn formatting() {
        assert_eq!(format(1234567.0), "1,234,567");
        assert_eq!(format(0.1 + 0.2), "0.3");
        assert_eq!(format(-2.5), "−2.5");
    }
}
