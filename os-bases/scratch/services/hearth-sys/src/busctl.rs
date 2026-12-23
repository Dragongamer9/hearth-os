//! `busctl`: asking a program over the message bus from a script (Hearth's helpers do, for power modes, controllers and
//! the rest): list, tree, get-property, set-property, call, introspect; answers as systemd's busctl writes them, --json=short too.

use serde_json::json;
use std::collections::VecDeque;
use zbus::blocking::Connection;
use zbus::zvariant::{Array, Dict, OwnedValue, Signature, Structure, StructureBuilder, Value};

type R<T> = Result<T, String>;

/// The first whole type of a signature, and the rest ("a{sv}u" -> "a{sv}", "u").
pub fn split(sig: &str) -> Option<(&str, &str)> {
    let b = sig.as_bytes();
    let n = match b.first()? {
        b'a' => 1 + split(&sig[1..])?.0.len(),
        o @ (b'(' | b'{') => {
            let close = if *o == b'(' { b')' } else { b'}' };
            let mut depth = 0;
            b.iter().position(|c| {
                depth += (c == o) as i32 - (*c == close) as i32;
                depth == 0
            })? + 1
        }
        _ => 1,
    };
    Some(sig.split_at(n))
}

fn value(sig: &str, args: &mut VecDeque<String>) -> R<Value<'static>> {
    let mut next = || args.pop_front().ok_or(format!("Too few parameters for signature {sig}."));
    fn num<T: std::str::FromStr>(s: String) -> R<T> {
        s.parse().map_err(|_| format!("Failed to parse \"{s}\"."))
    }
    Ok(match sig.as_bytes().first() {
        Some(b's') => Value::from(next()?),
        Some(b'o') => Value::from(zbus::zvariant::OwnedObjectPath::try_from(next()?).map_err(|e| e.to_string())?.into_inner()),
        Some(b'b') => match next()?.as_str() {
            "true" | "yes" | "1" | "on" => Value::from(true),
            "false" | "no" | "0" | "off" => Value::from(false),
            x => return Err(format!("Failed to parse \"{x}\".")),
        },
        Some(b'y') => Value::from(num::<u8>(next()?)?),
        Some(b'n') => Value::from(num::<i16>(next()?)?),
        Some(b'q') => Value::from(num::<u16>(next()?)?),
        Some(b'i') => Value::from(num::<i32>(next()?)?),
        Some(b'u') => Value::from(num::<u32>(next()?)?),
        Some(b'x') => Value::from(num::<i64>(next()?)?),
        Some(b't') => Value::from(num::<u64>(next()?)?),
        Some(b'd') => Value::from(num::<f64>(next()?)?),
        Some(b'v') => {
            let s = next()?;
            Value::Value(Box::new(value(&s, args)?))
        }
        Some(b'a') if sig[1..].starts_with('{') => {
            let n: usize = num(next()?)?;
            let inner = &sig[2..sig.len() - 1];
            let (k, v) = split(inner).ok_or("a bad signature")?;
            let s = |x: &str| Signature::try_from(x).map_err(|e| e.to_string());
            let mut d = Dict::new(&s(k)?, &s(v)?);
            for _ in 0..n {
                let (a, b) = (value(k, args)?, value(v, args)?);
                d.append(a, b).map_err(|e| e.to_string())?;
            }
            Value::Dict(d)
        }
        Some(b'a') => {
            let n: usize = num(next()?)?;
            let mut a = Array::new(&Signature::try_from(&sig[1..]).map_err(|e| e.to_string())?);
            for _ in 0..n {
                a.append(value(&sig[1..], args)?).map_err(|e| e.to_string())?;
            }
            Value::Array(a)
        }
        Some(b'(') => Value::Structure(structure(&sig[1..sig.len() - 1], args)?),
        _ => return Err(format!("Unknown signature type {sig}.")),
    })
}

fn structure(sig: &str, args: &mut VecDeque<String>) -> R<Structure<'static>> {
    let mut b = StructureBuilder::new();
    let mut rest = sig;
    while !rest.is_empty() {
        let (one, more) = split(rest).ok_or("a bad signature")?;
        b = b.append_field(value(one, args)?);
        rest = more;
    }
    b.build().map_err(|e| e.to_string())
}

fn data(v: &Value) -> serde_json::Value {
    match v {
        Value::U8(n) => json!(n),
        Value::Bool(b) => json!(b),
        Value::I16(n) => json!(n),
        Value::U16(n) => json!(n),
        Value::I32(n) => json!(n),
        Value::U32(n) => json!(n),
        Value::I64(n) => json!(n),
        Value::U64(n) => json!(n),
        Value::F64(n) => json!(n),
        Value::Str(s) => json!(s.as_str()),
        Value::ObjectPath(p) => json!(p.as_str()),
        Value::Signature(s) => json!(s.to_string()),
        Value::Value(v) => typed(v),
        Value::Array(a) => serde_json::Value::Array(a.iter().map(data).collect()),
        Value::Dict(d) => serde_json::Value::Object(d.iter().map(|(k, v)| (match data(k) { serde_json::Value::String(s) => s, o => o.to_string() }, data(v))).collect()),
        Value::Structure(s) => serde_json::Value::Array(s.fields().iter().map(data).collect()),
        _ => serde_json::Value::Null,
    }
}

fn typed(v: &Value) -> serde_json::Value {
    json!({"type": v.value_signature().to_string(), "data": data(v)})
}

/// systemd's plain words: a type, then the value (`s "text"`, `as 2 "a" "b"`).
fn words(v: &Value) -> String {
    match v {
        Value::Str(s) => format!("{:?}", s.as_str()),
        Value::ObjectPath(p) => format!("{:?}", p.as_str()),
        Value::Value(v) => format!("{} {}", v.value_signature(), words(v)),
        Value::Array(a) => std::iter::once(a.len().to_string()).chain(a.iter().map(words)).collect::<Vec<_>>().join(" "),
        Value::Dict(d) => std::iter::once(d.iter().count().to_string()).chain(d.iter().map(|(k, v)| format!("{} {}", words(k), words(v)))).collect::<Vec<_>>().join(" "),
        Value::Structure(s) => s.fields().iter().map(words).collect::<Vec<_>>().join(" "),
        o => data(o).to_string(),
    }
}

fn say(e: zbus::Error) -> String {
    match e {
        zbus::Error::MethodError(_, Some(t), _) => format!("Call failed: {t}"),
        e => format!("Call failed: {e}"),
    }
}

/// Every object a program has, from its own descriptions.
fn tree(c: &Connection, dest: &str, path: &str, out: &mut Vec<String>) -> R<()> {
    let x: String = c.call_method(Some(dest), path, Some("org.freedesktop.DBus.Introspectable"), "Introspect", &()).map_err(say)?.body().deserialize().map_err(|e| e.to_string())?;
    out.push(path.to_string());
    for n in nodes(&x) {
        if out.len() < 2000 {
            let _ = tree(c, dest, &if path == "/" { format!("/{n}") } else { format!("{path}/{n}") }, out);
        }
    }
    Ok(())
}

/// The children named in an object's description (<node name="..."/>).
pub fn nodes(xml: &str) -> Vec<String> {
    xml.split("<node").skip(1).filter_map(|t| t.split('>').next()?.split_once("name=")).filter_map(|(_, n)| {
        let q = n.chars().next()?;
        n[1..].split(q).next().map(str::to_string)
    }).filter(|n| !n.is_empty() && !n.starts_with('/')).collect()
}

pub fn command(args: &[String]) -> R<()> {
    let (mut user, mut js, mut acquired, mut activatable, mut legend) = (false, false, false, false, true);
    let mut w: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            // The words after the command are its own (a value may start with a dash).
            _ if w.len() > 1 => w.push(a.clone()),
            "--user" => user = true,
            "--system" | "--list" | "--no-pager" | "--quiet" | "-q" => {}
            "--json=short" | "--json=pretty" | "-j" => js = true,
            "--json=off" => js = false,
            "--acquired" => acquired = true,
            "--activatable" => activatable = true,
            "--no-legend" => legend = false,
            "--unique" => {}
            x if x.starts_with("--timeout=") || x.starts_with("--auto-start=") || x.starts_with("--expect-reply=") || x.starts_with("--allow-interactive-authorization=") => {}
            x if x.starts_with("--") => return Err(format!("busctl: unknown option {x}")),
            _ => w.push(a.clone()),
        }
    }
    let c = if user { Connection::session() } else { Connection::system() }.map_err(|e| format!("Failed to connect to bus: {e}"))?;
    let s: Vec<&str> = w.iter().map(String::as_str).collect();
    let show = |v: &Value| if js { println!("{}", typed(v)) } else { println!("{} {}", v.value_signature(), words(v)) };
    match s.as_slice() {
        [] | ["list"] => {
            let bus = zbus::blocking::fdo::DBusProxy::new(&c).map_err(say)?;
            let mut l: Vec<String> = Vec::new();
            if acquired || !activatable {
                l.extend(bus.list_names().map_err(|e| e.to_string())?.iter().map(|n| n.to_string()));
            }
            if activatable || !acquired {
                l.extend(bus.list_activatable_names().map_err(|e| e.to_string())?.iter().map(|n| n.to_string()));
            }
            l.sort();
            l.dedup();
            if legend {
                println!("{:<50} {:>7}", "NAME", "PID");
            }
            for n in l {
                let pid = n.as_str().try_into().ok().and_then(|b: zbus::names::BusName| bus.get_connection_unix_process_id(b).ok()).map(|p| p.to_string()).unwrap_or("-".into());
                println!("{n:<50} {pid:>7}");
            }
        }
        ["tree", dest] => {
            let mut v = Vec::new();
            tree(&c, dest, "/", &mut v)?;
            v.iter().for_each(|p| println!("{p}"));
        }
        ["introspect", dest, path, ..] => {
            let x: String = c.call_method(Some(*dest), *path, Some("org.freedesktop.DBus.Introspectable"), "Introspect", &()).map_err(say)?.body().deserialize().map_err(|e| e.to_string())?;
            let want = s.get(3);
            let mut iface = String::new();
            for l in x.split('<') {
                let name = l.split_once("name=\"").and_then(|(_, n)| n.split('"').next()).unwrap_or("");
                match l.split_whitespace().next() {
                    Some("interface") => {
                        iface = name.to_string();
                        if want.is_none_or(|w| *w == iface) {
                            println!("{iface} interface - - -");
                        }
                    }
                    Some(k @ ("method" | "signal" | "property")) if want.is_none_or(|w| *w == iface) => println!(".{name} {k}"),
                    _ => {}
                }
            }
        }
        ["get-property", dest, path, iface, names @ ..] if !names.is_empty() => {
            for n in names {
                let v: OwnedValue = c.call_method(Some(*dest), *path, Some("org.freedesktop.DBus.Properties"), "Get", &(*iface, *n)).map_err(|e| say(e).replace("Call failed", &format!("Failed to get property {n} on interface {iface}")))?.body().deserialize().map_err(|e| e.to_string())?;
                show(&v);
            }
        }
        ["set-property", dest, path, iface, name, sig, rest @ ..] => {
            let mut a: VecDeque<String> = rest.iter().map(|x| x.to_string()).collect();
            let v = value(sig, &mut a)?;
            if !a.is_empty() {
                return Err("Too many parameters for signature.".into());
            }
            c.call_method(Some(*dest), *path, Some("org.freedesktop.DBus.Properties"), "Set", &(*iface, *name, v)).map_err(|e| say(e).replace("Call failed", &format!("Failed to set property {name} on interface {iface}")))?;
        }
        ["call", dest, path, iface, method, rest @ ..] => {
            let iface = Some(*iface).filter(|i| !i.is_empty());
            let m = match rest {
                [] | [""] => c.call_method(Some(*dest), *path, iface, *method, &()),
                [sig, more @ ..] => {
                    let mut a: VecDeque<String> = more.iter().map(|x| x.to_string()).collect();
                    let b = structure(sig, &mut a)?;
                    if !a.is_empty() {
                        return Err("Too many parameters for signature.".into());
                    }
                    c.call_method(Some(*dest), *path, iface, *method, &b)
                }
            }
            .map_err(say)?;
            let body = m.body();
            let Ok(st) = body.deserialize::<Structure>() else { return Ok(()) };
            if js {
                println!("{}", json!({"type": st.fields().iter().map(|f| f.value_signature().to_string()).collect::<String>(), "data": st.fields().iter().map(data).collect::<Vec<_>>()}));
            } else if !st.fields().is_empty() {
                println!("{} {}", st.fields().iter().map(|f| f.value_signature().to_string()).collect::<String>(), st.fields().iter().map(words).collect::<Vec<_>>().join(" "));
            }
        }
        _ => return Err("busctl [--user] [--json=short] list | tree NAME | introspect NAME PATH | get-property NAME PATH INTERFACE PROPERTY | set-property ... SIGNATURE VALUE | call NAME PATH INTERFACE METHOD [SIGNATURE ARGUMENTS]".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(s: &str) -> VecDeque<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn signatures_and_values() {
        assert_eq!(split("a{sv}u"), Some(("a{sv}", "u")));
        assert_eq!(split("(s(ii))as"), Some(("(s(ii))", "as")));
        assert_eq!(split("aas"), Some(("aas", "")));
        let v = value("as", &mut q("2 a b")).unwrap();
        assert_eq!(typed(&v).to_string(), r#"{"data":["a","b"],"type":"as"}"#);
        assert_eq!(words(&v), "2 \"a\" \"b\"");
        let v = value("a{sv}", &mut q("1 on v b true")).err();
        assert!(v.is_some(), "a variant's own type comes first: 1 on b true");
        let v = value("a{sv}", &mut q("1 on b true")).unwrap();
        assert_eq!(data(&v).to_string(), r#"{"on":{"data":true,"type":"b"}}"#);
        assert!(value("as", &mut q("3 a b")).is_err());
        assert_eq!(value("d", &mut q("-1.5")).map(|v| words(&v)), Ok("-1.5".into()));
    }

    #[test]
    fn a_trees_children() {
        assert_eq!(nodes("<node>\n<interface name=\"x.y\"></interface><node name=\"card0\"/><node name='card1'/></node>"), ["card0", "card1"]);
    }
}
