//! hearth-services: your own background services (systemd --user): what runs, what starts at sign-in, and switching it.
//! Hearth's own and what the desktop stands on are listed but locked.
use super::*;
use crate::obj;

const LOCKED: &[(&[&str], &str)] = &[
    (&["pipewire", "wireplumber", "pulseaudio", "filter-chain"], "Sound"),
    (&["dbus"], "Apps talk to each other through it"),
    (&["xdg-desktop-portal", "xdg-document-portal", "xdg-permission-store", "xdg-user-dirs"], "File choosers, screen sharing and app permissions"),
    (&["at-spi", "orca"], "Accessibility"),
    (&["speech-dispatcher", "speechd"], "The screen reader and read-aloud speak through it"),
    (&["obex", "bluetooth-obex"], "Sending and receiving files over Bluetooth"),
    (&["gnome-keyring", "gcr-ssh-agent", "ssh-agent", "gpg-agent", "kwalletd"], "Your saved passwords"),
    (&["gvfs", "tracker", "localsearch"], "Drives, phones and network folders in the file manager"),
    (&["plasma-", "kwin", "kde", "ksmserver", "kded"], "The desktop's own"),
    (&["systemd-", "init", "basic", "graphical-session", "default"], "systemd"),
    (&["flatpak-", "podman", "steam", "decky"], "Apps and games need it"),
];
const STATES: [&str; 5] = ["enabled", "disabled", "enabled-runtime", "linked", "masked"];

fn why_locked(u: &str) -> &'static str {
    if ["nimbus", "hearth"].iter().any(|w| u.strip_prefix(w).is_some_and(|r| r.starts_with(['-', '.', '@']))) { return "Hearth's own: it's switched on its own page in Settings"; }
    LOCKED.iter().find(|l| l.0.iter().any(|w| u.starts_with(w))).map(|l| l.1).unwrap_or("")
}
fn unit_files(t: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for l in t.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 2 || !f[0].ends_with(".service") || f[0].contains("@.") { continue; }
        match out.iter_mut().find(|x| x.0 == f[0]) { Some(x) => x.1 = f[1].into(), None => out.push((f[0].into(), f[1].into())) }
    }
    out
}
fn list() -> Res {
    let (code, out, err) = tell(&["systemctl", "--user", "list-unit-files", "--type=service", "--no-legend", "--no-pager"], 30.0);
    if code != 0 && out.is_empty() { return no(format!("couldn't ask systemd ({})", last_line(&err, 120).unwrap_or_else(|| "no answer".into()))); }
    let files: Vec<_> = unit_files(&out).into_iter().filter(|f| STATES.contains(&f.1.as_str())).collect();
    let mut info = String::new();
    if !files.is_empty() {
        let mut names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        names.sort();
        let mut cmd = vec!["systemctl", "--user", "show", "--no-pager", "-p", "Id,Description,ActiveState,SubState,UnitFileState"];
        cmd.extend(names);
        info = tell(&cmd, 30.0).1;
    }
    // Blocks of KEY=VALUE with an empty line between.
    let blocks: Vec<Vec<(&str, &str)>> = info.split("\n\n").map(|b| b.lines().map(|l| l.split_once('=').unwrap_or((l, ""))).collect()).collect();
    let mut rows: Vec<(bool, String, J)> = files.iter().map(|(u, state)| {
        let b = blocks.iter().rfind(|b| b.iter().any(|x| x.0 == "Id" && x.1 == u));
        let get = |k: &str| b.and_then(|b| b.iter().rfind(|x| x.0 == k)).map(|x| x.1).unwrap_or("");
        let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() };
        let (why, name, st) = (why_locked(u), or(get("Description"), &u[..u.len() - 8]), or(get("UnitFileState"), state));
        let row = obj! {"id" => u, "name" => &name, "running" => get("ActiveState") == "active", "sub" => get("SubState"), "enabled" => st.starts_with("enabled") || state == "linked",
            "state" => &st, "locked" => !why.is_empty(), "why" => why};
        (!why.is_empty(), name.to_lowercase(), row)
    }).collect();
    rows.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    Ok(obj! {"services" => rows.into_iter().map(|r| r.2).collect::<Vec<J>>()})
}
fn set(unit: &str, on: bool) -> Res {
    let ok = unit.strip_suffix(".service").is_some_and(|b| (1..=200).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_alphanumeric() || b":_.\\-".contains(&c)));
    if !ok || unit.contains("@.") { return no("not a service name"); }
    let why = why_locked(unit);
    if !why.is_empty() { return no(format!("this one isn't switched here ({why})")); }
    let (_, out, _) = tell(&["systemctl", "--user", "list-unit-files", "--type=service", "--no-legend", "--no-pager", unit], 30.0);
    let Some((_, state)) = unit_files(&out).into_iter().find(|f| f.0 == unit) else { return no("there's no such service of yours") };
    let must = |what: &[&str]| {
        let cmd: Vec<&str> = ["systemctl", "--user"].iter().chain(what).copied().chain([unit]).collect();
        let (code, out, err) = tell(&cmd, 60.0);
        if code == 0 { Ok(()) } else { no(last_line(if err.is_empty() { &out } else { &err }, 200).unwrap_or_else(|| "systemd said no".into())) }
    };
    if on {
        if state == "masked" { must(&["unmask"])?; }          // masked here earlier: a service every account starts
        must(&["enable", "--now"])?;
    } else {
        must(&["disable", "--now"])?;
        // One that's enabled for every account stays so after disable: it's masked for you instead, which "on" undoes.
        if tell(&["systemctl", "--user", "is-enabled", unit], 30.0).1.trim().starts_with("enabled") { must(&["mask", "--now"])?; }
    }
    Ok(obj! {"ok" => true, "id" => unit, "on" => on})
}
pub fn main(a: &[String]) -> i32 {
    let a = py::args(a);
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    answer(match a[..] { ["list", ..] => Some(list()), ["set", u, w @ ("on" | "off")] => Some(set(u, w == "on")), _ => None })
}
