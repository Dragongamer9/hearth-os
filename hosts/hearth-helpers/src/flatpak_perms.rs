//! hearth-flatpak-perms: Settings › Apps › App permissions. What each Flatpak app may reach, as the app asks for it and
//! as you changed it. A change is Flatpak's own override for you; only its own options, always as argument lists.

use crate::common::py::*;
use crate::out;
use serde_json::{json, Value};
use std::collections::HashMap;

/// key, label, sub, context group, value, flatpak's on option, its off option
type Perm = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str);
#[rustfmt::skip]
const PERMS: [Perm; 12] = [
    ("network", "Internet", "Reach the internet and your network", "shared", "network", "--share=network", "--unshare=network"),
    ("pulseaudio", "Sound", "Play sound and use the microphone", "sockets", "pulseaudio", "--socket=pulseaudio", "--nosocket=pulseaudio"),
    ("home", "Your home folder", "Open and change your files", "filesystems", "home", "--filesystem=home", "--nofilesystem=home"),
    ("host", "All files", "Every file on this PC, drives too", "filesystems", "host", "--filesystem=host", "--nofilesystem=host"),
    ("xdg-download", "Downloads", "Your Downloads folder", "filesystems", "xdg-download", "--filesystem=xdg-download", "--nofilesystem=xdg-download"),
    ("xdg-pictures", "Pictures", "Your Pictures folder", "filesystems", "xdg-pictures", "--filesystem=xdg-pictures", "--nofilesystem=xdg-pictures"),
    ("xdg-documents", "Documents", "Your Documents folder", "filesystems", "xdg-documents", "--filesystem=xdg-documents", "--nofilesystem=xdg-documents"),
    ("devices", "Devices", "Controllers, webcams, USB devices", "devices", "all", "--device=all", "--nodevice=all"),
    ("dri", "Graphics card", "Draw with the graphics card (games, video)", "devices", "dri", "--device=dri", "--nodevice=dri"),
    ("bluetooth", "Bluetooth", "Talk to Bluetooth devices directly", "sockets", "bluetooth", "--allow=bluetooth", "--disallow=bluetooth"),
    ("wayland", "Wayland windows", "Its windows on the screen (Wayland)", "sockets", "wayland", "--socket=wayland", "--nosocket=wayland"),
    ("x11", "X11 windows", "Older-style windows (X11): such apps can see other X11 apps", "sockets", "x11", "--socket=x11", "--nosocket=x11"),
];

pub fn run(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a[..] {
        ["list", ..] => apps(),
        ["get", app] => ready(app).and_then(|_| get(app)),
        ["set", app, key, v] => ready(app).and_then(|_| set(app, key, v)),
        ["reset", app] => ready(app).and_then(|_| change(app, "--reset")),
        _ => { out!("{}", include_str!("flatpak_perms.txt")); return 2; }
    };
    match r { Ok(v) => { out!("{}", dumps(&v)); 0 } Err(e) => { out!("error: {}", e.0); 1 } }
}

/// An app's id: three parts or more, starting with a letter. Never an option or a path.
fn is_app(id: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    id.starts_with(|c: char| c.is_ascii_alphabetic()) && id.split('.').count() >= 3 && id.split('.').all(|p| !p.is_empty() && p.chars().all(ok))
}
fn need() -> Res<()> { if which("flatpak").is_some() { Ok(()) } else { fail("Flatpak isn't on this system") } }
fn ready(app: &str) -> Res<()> { need()?; if is_app(app) { Ok(()) } else { fail("not a Flatpak app") } }
fn flatpak(args: &[&str]) -> Done {
    let mut c = vec!["flatpak"];
    c.extend(args);
    run_with(&c, 30.0, Some(b""), &[]).unwrap_or_else(|e| Done { code: 127, out: String::new(), err: e.to_string() })
}

fn apps() -> Res<Value> {
    need()?;
    let r = flatpak(&["list", "--app", "--columns=application,name,origin"]);
    if !r.ok() { return fail("couldn't list the apps"); }
    let mut out: Vec<(String, String, String)> = r.out.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').map(str::trim).collect();
        if f.len() < 2 || !is_app(f[0]) { return None; }
        Some((f[0].into(), if f[1].is_empty() { f[0] } else { f[1] }.into(), f.get(2).copied().unwrap_or("").into()))
    }).collect();
    out.sort_by_key(|a| a.1.to_lowercase());
    let mut seen = std::collections::HashSet::new();
    out.retain(|a| seen.insert(a.0.clone()));
    Ok(json!({"apps": out.iter().map(|(id, name, origin)| json!({"id": id, "name": name, "origin": origin})).collect::<Vec<_>>()}))
}

type Context = HashMap<String, Vec<String>>;
/// The [Context] of an app's own list or of your changes; a value starting with ! is taken away. Bluetooth is one of
/// Flatpak's "features".
fn context(text: &str) -> Context {
    let (mut out, mut sec) = (Context::new(), "");
    for l in text.lines().map(str::trim) {
        if let Some(s) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) { sec = s; }
        else if let (true, Some((k, v))) = (sec == "Context", l.split_once('=')) {
            out.insert(k.trim().into(), v.split(';').filter(|x| !x.is_empty()).map(String::from).collect());
        }
    }
    let bt: Vec<String> = out.get("features").into_iter().flatten().filter(|f| f.trim_start_matches('!') == "bluetooth").cloned().collect();
    if !bt.is_empty() { out.entry("sockets".into()).or_default().extend(bt); }
    out
}
/// Said yes, said no, or not said; a folder with ":ro" after it counts.
fn has(c: &Context, group: &str, value: &str) -> Option<bool> {
    c.get(group)?.iter().map(|v| v.split(':').next().unwrap_or("")).find_map(|b| if b == value { Some(true) } else if b.strip_prefix('!') == Some(value) { Some(false) } else { None })
}
fn get(app: &str) -> Res<Value> {
    let m = flatpak(&["info", "-M", app]);
    if !m.ok() { return fail("that app isn't installed"); }
    let o = flatpak(&["override", "--user", "--show", app]);
    let (m, o) = (context(&m.out), context(if o.ok() { &o.out } else { "" }));
    let perms: Vec<Value> = PERMS.iter().map(|(key, label, sub, group, value, ..)| {
        let (asks, yours) = (has(&m, group, value) == Some(true), has(&o, group, value));
        json!({"key": key, "label": label, "sub": sub, "app": asks, "now": yours.unwrap_or(asks), "changed": yours.is_some_and(|y| y != asks)})
    }).collect();
    Ok(json!({"id": app, "perms": perms}))
}
fn set(app: &str, key: &str, v: &str) -> Res<Value> {
    match (PERMS.iter().find(|p| p.0 == key), v) { (Some(p), "on") => change(app, p.5), (Some(p), "off") => change(app, p.6), _ => fail("not a permission") }
}
fn change(app: &str, option: &str) -> Res<Value> {
    let r = flatpak(&["override", "--user", option, app]);
    if !r.ok() {
        let said = cut(if r.err.is_empty() { &r.out } else { &r.err }.trim(), 200);
        return fail(if said.is_empty() { "Flatpak said no".into() } else { said });
    }
    get(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_app_ids_reach_flatpak() {
        for id in ["org.gimp.GIMP", "io.github.kolunmi.Bazaar", "com.x-y.a_b.C"] { assert!(is_app(id), "{id}"); }
        for id in ["", "gimp", "a.b", "--system.a.b", "org.gimp.GIMP;id", "org..GIMP", "../a.b.c", "org.gimp.GI MP", "1a.b.c", "org.gimp.GIMP\n"] { assert!(!is_app(id), "{id}"); }
    }
}
