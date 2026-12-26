//! Reading JSON someone else wrote as loosely as Python does (bool(x), str(x or ''), float(x)).

use serde_json::Value;

/// bool(x)
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// str(x or '')
pub fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        v if !truthy(v) => String::new(),
        Value::Bool(_) => "True".into(),
        v => super::json::dumps(v),
    }
}

/// float(x): a number, or text that is one. None: it isn't.
pub fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(*b as u8 as f64),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// repr(text), for the logs.
pub fn repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut o = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if c == q => { o.push('\\'); o.push(c); }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => o.push_str(&format!("\\x{:02x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push(q);
    o
}

/// str(x)
pub fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        v => super::json::dumps(v),
    }
}

/// A number, and not true or false.
pub fn num(v: &Value) -> Option<f64> { if v.is_number() { v.as_f64() } else { None } }

/// "rog_ally 2x" → "Rog_Ally 2X", as text.title() does it.
pub fn title_case(s: &str) -> String {
    let mut in_word = false;
    s.chars().map(|c| {
        let up = !in_word;
        in_word = c.is_alphabetic();
        if up { c.to_uppercase().to_string() } else { c.to_lowercase().to_string() }
    }).collect()
}

/// text.capitalize()
pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().to_string() + &c.as_str().to_lowercase()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn as_python_reads_and_writes_them() {
        assert_eq!((title_case("legion gos"), title_case("a1b c"), capitalize("tdp MODE")), ("Legion Gos".into(), "A1B C".into(), "Tdp mode".into()));
        assert_eq!((py_str(&json!(true)), py_str(&json!(1.0)), py_str(&json!("x"))), ("True".into(), "1.0".into(), "x".into()));
        assert_eq!((text(&json!(null)), text(&json!(0)), text(&json!(5))), (String::new(), String::new(), "5".into()));
        assert_eq!(repr("it's"), "\"it's\"");
    }
}
