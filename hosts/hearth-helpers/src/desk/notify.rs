//! hearth-notify: each app's notification settings (~/.config/nimbus/notify-apps.json).
use super::*;
use crate::files::base::config_dir;
use crate::obj;
use crate::settings_io as hs;

fn file() -> String { py::path::joins(&config_dir(), &["nimbus", "notify-apps.json"]) }
fn defaults() -> J { obj! {"allow" => true, "sound" => false, "lockScreen" => false, "priority" => "normal"} }
fn get() -> J {
    let raw = hs::load(&file());
    let apps = raw.get("apps").items().iter().filter(|(_, v)| v.is_obj()).cloned().collect();
    obj! {"apps" => J::Obj(apps), "defaults" => defaults()}
}
/// Changes one app's part under the lock; the rest of the file stays.
fn change(name: &str, how: impl FnOnce(&mut J)) -> Res {
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(|c| (c as u32) < 32) { return no("not an app name"); }
    hs::update(&file(), Some(2), |d| {
        let mut apps = if d.get("apps").is_obj() { d.get("apps").clone() } else { obj! {} };
        let mut app = if apps.get(name).is_obj() { apps.get(name).clone() } else { obj! {} };
        how(&mut app);
        if app.truthy() { apps.set(name, app); } else { apps.pop(name); }
        d.set("apps", apps);
    })?;
    Ok(get())
}
fn set(name: &str, key: &str, value: &str) -> Res {
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(|c| (c as u32) < 32) { return no("not an app name"); }
    let v = match (key, value) {
        ("allow" | "sound" | "lockScreen", "on" | "off") => J::Bool(value == "on"),
        ("priority", "low" | "normal" | "high") => J::from(value),
        _ => return no("unknown setting"),
    };
    let low = name.to_lowercase();
    let own = ["hearth", "nimbus", "mantel", "task manager"].iter().any(|w| low.strip_prefix(w).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_')));
    if own && key == "allow" && value == "off" { return no("Hearth's own notifications can't be turned off"); }
    // Only what differs from the defaults is kept.
    change(name, |app| if v == *defaults().get(key) { app.pop(key); } else { app.set(key, v); })
}
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    answer(match a[..] {
        ["get", ..] => Some(Ok(get())),
        ["set", n, k, v] => Some(set(n, k, v)),
        ["reset", n] => Some(change(n, |app| *app = obj! {})),
        _ => None,
    })
}
