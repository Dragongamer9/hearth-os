//! JSON exactly as Python's json.dumps writes it, so nothing that reads it can tell which program answered.

use serde_json::Value;

/// json.dumps(v): ", " and ": " between, everything but ASCII as \uXXXX.
pub fn dumps(v: &Value) -> String { let mut s = String::new(); put(&mut s, v, true, None, 0); s }
/// json.dumps(v, ensure_ascii=False)
pub fn dumps_utf8(v: &Value) -> String { let mut s = String::new(); put(&mut s, v, false, None, 0); s }
/// json.dumps(v, indent=n) with or without ensure_ascii
pub fn dumps_indent(v: &Value, n: usize, ascii: bool) -> String { let mut s = String::new(); put(&mut s, v, ascii, Some(n), 0); s }

fn put(s: &mut String, v: &Value, ascii: bool, ind: Option<usize>, depth: usize) {
    let line = |s: &mut String, d: usize| if let Some(n) = ind { s.push('\n'); s.extend(std::iter::repeat(' ').take(n * d)); };
    let comma = if ind.is_some() { "," } else { ", " };
    match v {
        Value::Null => s.push_str("null"),
        Value::Bool(b) => s.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => match (n.is_f64(), n.as_f64()) { (true, Some(f)) => s.push_str(&float(f)), _ => s.push_str(&n.to_string()) },
        Value::String(t) => text(s, t, ascii),
        Value::Array(a) if a.is_empty() => s.push_str("[]"),
        Value::Object(o) if o.is_empty() => s.push_str("{}"),
        Value::Array(a) => {
            s.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 { s.push_str(comma); }
                line(s, depth + 1);
                put(s, x, ascii, ind, depth + 1);
            }
            line(s, depth);
            s.push(']');
        }
        Value::Object(o) => {
            s.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 { s.push_str(comma); }
                line(s, depth + 1);
                text(s, k, ascii);
                s.push_str(": ");
                put(s, x, ascii, ind, depth + 1);
            }
            line(s, depth);
            s.push('}');
        }
    }
}

fn text(s: &mut String, t: &str, ascii: bool) {
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            '\u{8}' => s.push_str("\\b"),
            '\u{c}' => s.push_str("\\f"),
            c if (c as u32) < 0x20 || (ascii && (c as u32) > 0x7e) => {
                let mut b = [0u16; 2];
                for u in c.encode_utf16(&mut b) { s.push_str(&format!("\\u{:04x}", u)); }
            }
            c => s.push(c),
        }
    }
    s.push('"');
}

/// repr(float): the shortest number that reads back the same; 1e16 and up, or under 0.0001, with an exponent.
pub fn float(f: f64) -> String {
    if f.is_nan() { return "NaN".into(); }
    if f.is_infinite() { return if f > 0.0 { "Infinity".into() } else { "-Infinity".into() }; }
    if f == 0.0 { return if f.is_sign_negative() { "-0.0".into() } else { "0.0".into() }; }
    let e = format!("{f:e}");
    let (m, x) = e.split_once('e').unwrap();
    let x: i32 = x.parse().unwrap();
    if (-4..16).contains(&x) {
        let p = format!("{f}");
        if p.contains('.') { p } else { p + ".0" }
    } else {
        format!("{m}e{}{:02}", if x < 0 { '-' } else { '+' }, x.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_what_python_writes() {
        // Each right side is what python3's json.dumps printed.
        assert_eq!(dumps(&json!({"b": 1, "a": [true, null, 1.0, 0.1], "é": "\u{1f525}\n\u{7f}"})),
                   "{\"b\": 1, \"a\": [true, null, 1.0, 0.1], \"\\u00e9\": \"\\ud83d\\udd25\\n\\u007f\"}");
        assert_eq!(dumps_utf8(&json!(["é"])), "[\"é\"]");
        assert_eq!(dumps_indent(&json!({"a": [1, {}], "b": []}), 2, true), "{\n  \"a\": [\n    1,\n    {}\n  ],\n  \"b\": []\n}");
        for (f, t) in [(1e16, "1e+16"), (1e15, "1000000000000000.0"), (0.0001, "0.0001"), (0.00001, "1e-05"), (1.5e-7, "1.5e-07"), (-2.5, "-2.5"), (123456789.125, "123456789.125"), (1e100, "1e+100")] {
            assert_eq!(float(f), t);
        }
    }
}
