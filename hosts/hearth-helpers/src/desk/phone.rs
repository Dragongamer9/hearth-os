//! hearth-phone: Settings › Phone's and Quick Access' way to the running Hearth Connect (hosts/hearth-connect).
use super::*;
use crate::obj;
use crate::py::path::*;
use std::io::{Read, Write};
use std::time::Duration;

fn bin() -> String { py::env("HEARTH_CONNECT_BIN").or_else(|| run::which("hearth-connect")).unwrap_or_else(|| "/usr/bin/hearth-connect".into()) }
fn socket() -> String {
    if let Some(p) = py::env("HEARTH_CONNECT_SOCKET") { return p; }
    let r = format!("/run/user/{}", uid());
    joins(&if isdir(&r) { r } else { py::env("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()) }, &["hearth", "connect.sock"])
}
/// One request to the running service and its answer.
fn call(cmd: &str, args: J, secs: u64) -> Res {
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(py::p(&socket())) else { return no("Phone link isn't running") };
    let limit = Some(Duration::from_secs(secs));
    s.set_read_timeout(limit)?;
    s.set_write_timeout(limit)?;
    let slow = |e: std::io::Error| if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) { No("timed out".into()) } else { e.into() };
    s.write_all((obj! {"id" => 1, "cmd" => cmd, "args" => args}.dumps() + "\n").as_bytes()).map_err(slow)?;
    let (mut buf, mut part) = (Vec::new(), [0u8; 65536]);
    loop {
        let n = s.read(&mut part).map_err(slow)?;
        if n == 0 { return no("The service closed the connection"); }
        buf.extend(&part[..n]);
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let Some(v) = json::loads_bytes(&line) else { continue };
            if v.has("event") { continue; }                   // news for whoever listens, not our answer
            if v.get("ok").truthy() { return Ok(v.get("data").clone()); }
            return no(Some(v.get("error").s()).filter(|e| !e.is_empty()).unwrap_or("That didn't work"));
        }
    }
}
fn state() -> J {
    let b = bin();
    let st = call("state", obj! {}, 5).unwrap_or(J::Null);
    let there = exists(&b);
    let on = there && run::run(&[b.as_str(), "--is-enabled"], 10.0).ok().and_then(|d| json::loads(d.out.trim().lines().last()?)).is_some_and(|v| v.get("enabled").truthy());
    obj! {"installed" => there, "enabled" => on, "running" => !st.is_null(), "state" => st}
}
/// "Off", "Pixel 8 · 81%"…
fn line(s: &J) -> String {
    if !s.get("installed").truthy() { return "Not installed".into(); }
    if !s.get("running").truthy() { return "Off".into(); }
    let phones: Vec<&J> = s.get("state").get("devices").arr().iter().filter(|d| d.get("paired").truthy()).collect();
    let Some(first) = phones.first() else { return "No phone paired".into() };
    let Some(d) = phones.iter().find(|d| d.get("reachable").truthy()) else { return format!("{} · not connected", first.get("name").s()) };
    let more = d.get("battery").get("charge").i().filter(|c| *c >= 0).map(|c| format!("{c}%")).unwrap_or_else(|| "connected".into());
    format!("{} · {more}", d.get("name").s())
}
fn tile() -> J {
    let s = state();
    let g = |k: &str| s.get(k).clone();
    let phones: Vec<J> = s.get("state").get("devices").arr().iter().filter(|d| d.get("paired").truthy())
        .map(|d| J::Obj(["id", "name", "reachable", "battery"].iter().map(|k| (k.to_string(), d.get(k).clone())).collect())).collect();
    obj! {"enabled" => g("enabled"), "running" => g("running"), "installed" => g("installed"), "phones" => phones, "line" => line(&s)}
}
fn ask(cmd: &str) -> Res {
    let t = Some(input()).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "{}".into());
    let Some(args) = json::loads(&t) else { return no("bad input") };
    // Asked once: something like "ring my phone" isn't done twice.
    crate::switch::changing("The answer was lost");
    Ok(match call(cmd, if args.truthy() { args } else { obj! {} }, 20)? { J::Null => obj! {}, v @ J::Obj(_) => v, v => obj! {"list" => v} })
}
fn switch(on: bool) -> Res {
    let b = bin();
    if !exists(&b) { return no("Hearth Connect isn't installed"); }
    match run::run(&[b.as_str(), if on { "--turn-on" } else { "--turn-off" }], 30.0) {
        Ok(d) if d.ok() => Ok(state()),
        Ok(d) => no(last_line(run::why(&d), 400).unwrap_or_else(|| "That didn't work".into())),
        Err(e) => no(e.to_string()),
    }
}
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    answer(match a[..] {
        ["state", ..] => Some(Ok(state())),
        ["tile", ..] => Some(Ok(tile())),
        ["call", c, ..] => Some(ask(c)),
        ["on", ..] => Some(switch(true)),
        ["off", ..] => Some(switch(false)),
        _ => None,
    })
}
