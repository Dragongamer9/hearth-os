//! What's remembered: whole files only, the one before kept beside it, and one that can't be read is never written over.

use serde_json::{json, Value};
use std::path::Path;

pub const EVENTS: &str = "/data/system/memory-events.json";

pub fn whole(f: &Path, text: &str) -> Result<(), String> {
    use std::io::Write;
    let e = |x: std::io::Error| format!("{}: {x}", f.display());
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(e)?;
    }
    let t = f.with_file_name(format!(".{}.new", f.file_name().unwrap_or_default().to_string_lossy()));
    let mut o = std::fs::File::create(&t).map_err(e)?;
    o.write_all(text.as_bytes()).and_then(|()| o.sync_all()).map_err(e)?;
    std::fs::rename(&t, f).map_err(e)?;
    if let Some(d) = f.parent() {
        let _ = std::fs::File::open(d).and_then(|d| d.sync_all());
    }
    Ok(())
}

/// Nothing there is an empty one; one that's there and can't be read is an error.
pub fn read(f: &Path) -> Result<Value, String> {
    match std::fs::read_to_string(f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("{}: {e}", f.display())),
        Ok(t) => serde_json::from_str::<Value>(&t).ok().filter(Value::is_object).ok_or(format!("{} can't be read: it's left as it is, and nothing was changed", f.display())),
    }
}

pub fn write(f: &Path, v: &Value) -> Result<(), String> {
    if let Ok(old) = std::fs::read_to_string(f) {
        let _ = whole(&f.with_extension("bak"), &old);
    }
    whole(f, &(v.to_string() + "\n"))
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// What happened, for the Memory app: the newest first, twenty of them.
pub fn happened(title: &str, line: &str, kind: &str) {
    let f = Path::new(EVENTS);
    let mut v: Vec<Value> = std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v.insert(0, json!({"at": now(), "title": title, "line": line, "kind": kind}));
    v.truncate(20);
    let _ = whole(f, &(Value::from(v).to_string() + "\n"));
    eprintln!("memory: {title}. {line}");
}

pub fn events() -> Value {
    std::fs::read_to_string(EVENTS).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!([]))
}

/// The build machines' own virtual PCs: a pretend card and smaller sizes, only when the start line says it's a test.
pub fn test() -> Option<Value> {
    let line = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
    line.split_whitespace().any(|w| w == "hearth.test=1").then(|| std::fs::read_to_string("/run/brackhorn/memory/test.json").ok())?.and_then(|t| serde_json::from_str(&t).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_that_cant_be_read_is_left() {
        let f = std::env::temp_dir().join(format!("bm-kept-{}", std::process::id()));
        assert_eq!(read(&f).unwrap(), json!({}));
        write(&f, &json!({"a": 1})).unwrap();
        write(&f, &json!({"a": 2})).unwrap();
        assert_eq!((read(&f).unwrap()["a"].as_u64(), read(&f.with_extension("bak")).unwrap()["a"].as_u64()), (Some(2), Some(1)));
        std::fs::write(&f, "{half").unwrap();
        assert!(read(&f).is_err());
        let _ = (std::fs::remove_file(&f), std::fs::remove_file(f.with_extension("bak")));
    }
}
