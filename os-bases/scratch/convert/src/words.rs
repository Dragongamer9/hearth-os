//! What a package brings and what its scripts would do, in words; and what can't be an app. Read, never run.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use crate::read::{Package, What};

/// (what a line calls, what that's for, does Hearth do it itself?)
const CALLS: [(&str, &str, bool); 24] = [
    ("adduser", "makes an account for its service", true),
    ("useradd", "makes an account for its service", true),
    ("systemd-sysusers", "makes an account for its service", true),
    ("groupadd", "makes a group", true),
    ("addgroup", "makes a group", true),
    ("deb-systemd-", "turns its service on", true),
    ("systemctl", "turns its service on", true),
    ("invoke-rc.d", "starts its service", true),
    ("systemd-tmpfiles", "makes its folders", true),
    ("update-desktop-database", "adds its menu entry", true),
    ("gtk-update-icon-cache", "adds its icon", true),
    ("update-mime-database", "says which files it opens", true),
    ("ldconfig", "says where its libraries are", true),
    ("glib-compile-schemas", "adds its settings", true),
    ("update-alternatives", "makes itself the one for a command", true),
    ("sources.list.d", "adds its maker's list of updates", true),
    ("yum.repos.d", "adds its maker's list of updates", true),
    ("apt-key", "adds its maker's key", true),
    ("trusted.gpg.d", "adds its maker's key", true),
    ("modprobe", "loads a driver", false),
    ("dkms", "builds a driver", false),
    ("setcap", "gives a program more rights", false),
    ("udevadm", "has the device rules read again", true),
    ("xdg-", "adds its menu entry", true),
];

/// Lines that decide or say something and change nothing by themselves.
fn only_shell(l: &str) -> bool {
    let first = l.split([' ', ';', '(']).next().unwrap_or("");
    l.is_empty()
        || l.starts_with('#')
        || l.starts_with("--")
        || l.ends_with(')') && !l.contains('$')
        || l.contains("()")
        || ["set", "if", "then", "else", "elif", "fi", "case", "esac", "for", "do", "done", "while", ";;", "exit", "return", "echo", "printf", "true", ":", "{", "}", "local", "break", "[", "test", "export", "cat"]
            .contains(&first)
        || first.split_once('=').is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

/// (what they do, the same but not here, lines nobody can tell about)
pub fn scripts(p: &Package) -> (BTreeSet<&'static str>, BTreeSet<&'static str>, Vec<String>) {
    let (mut does, mut not, mut unknown) = (BTreeSet::new(), BTreeSet::new(), Vec::new());
    for (when, text) in &p.scripts {
        if when.contains("remov") && !when.contains("install") {
            continue; // nothing of it stays: it isn't in the system
        }
        for l in text.replace("\\\n", " ").lines().map(str::trim) {
            if l.starts_with("dpkg-maintscript-helper") {
                continue; // about versions from before: there are none here
            }
            match CALLS.iter().find(|(c, ..)| l.contains(c) && !l.starts_with('#')) {
                Some((_, w, true)) => {
                    does.insert(*w);
                }
                Some((_, w, false)) => {
                    not.insert(*w);
                }
                None if only_shell(l) => {}
                None => unknown.push(l.chars().take(160).collect()),
            }
        }
    }
    (does, not, unknown)
}

/// What the Hearth Store has already, made for this PC.
pub fn in_the_store(name: &str) -> Option<&'static str> {
    ["steam", "steam-launcher", "steam-installer", "steam-libs"].contains(&name).then_some("Steam is in the Hearth Store already, made for this PC: get it there.")
}

pub fn look(p: &Package) -> std::io::Result<Value> {
    let (mut menu, mut commands, mut services, mut own_services, mut setuid, mut cant, mut size) = (vec![], vec![], vec![], vec![], vec![], BTreeSet::new(), 0u64);
    let (mut full_rights, mut printer) = (vec![], false);
    let (mut never, mut modules, mut kernel) = (None::<&str>, false, false);
    p.each(&mut |e, r| {
        let s = e.path.display().to_string();
        let name = s.rsplit('/').next().unwrap_or("").to_string();
        let file = e.what == What::File;
        if file && s.ends_with(".service") && s.contains("systemd/system/") {
            let mut t = String::new();
            size += std::io::Read::read_to_string(r, &mut t).unwrap_or(0) as u64;
            if !["User=", "DynamicUser=yes", "DynamicUser=true"].iter().any(|w| t.lines().any(|l| l.starts_with(w))) {
                full_rights.push(s.rsplit('/').next().unwrap_or("").to_string());
            }
        } else if file {
            size += std::io::copy(r, &mut std::io::sink())?;
        }
        if e.what == What::Dir {
            return Ok(());
        }
        let dir = &s[..s.len() - name.len()];
        match dir {
            "usr/share/applications/" if name.ends_with(".desktop") => menu.push(name),
            "usr/bin/" | "bin/" | "usr/sbin/" | "sbin/" | "usr/games/" => commands.push(name),
            "usr/lib/systemd/system/" | "lib/systemd/system/" | "etc/systemd/system/" if name.ends_with(".service") => services.push(name),
            "usr/lib/systemd/user/" if name.ends_with(".service") => own_services.push(name),
            "usr/share/dbus-1/system.d/" | "etc/dbus-1/system.d/" | "usr/share/dbus-1/system-services/" => {
                cant.insert("its place on the system's own message bus");
            }
            "usr/share/polkit-1/actions/" => {
                cant.insert("its own questions for an administrator's password");
            }
            "usr/share/wayland-sessions/" | "usr/share/xsessions/" => never = Some("It's a desktop: the thing every app runs on, not an app."),
            "usr/lib/security/" | "lib/security/" | "usr/lib64/security/" | "usr/lib/x86_64-linux-gnu/security/" => {
                cant.insert("its part in signing in");
            }
            "etc/cron.d/" | "etc/cron.daily/" => {
                cant.insert("what it does on a clock by the old way (cron)");
            }
            _ => {}
        }
        if s.starts_with("boot/vmlinuz") || dir.ends_with("/kernel/") || s.ends_with("/vmlinuz") {
            kernel = true;
        }
        if s.contains("lib/cups/") || s.starts_with("usr/share/ppd/") || s.contains("share/cups/model/") {
            printer = true;
        }
        if s.contains("lib/modules/") && s.contains(".ko") || s.ends_with("/dkms.conf") {
            modules = true;
        }
        if file && e.mode & 0o6000 != 0 {
            setuid.push(s);
        }
        Ok(())
    })?;
    if kernel {
        never = Some("It's a kernel: the heart of a system, not an app.");
    } else if modules && menu.is_empty() && commands.is_empty() {
        never = Some("It's a driver: a part of the system itself, not an app.");
    } else if modules {
        cant.insert("the driver in it");
    } else if p.get("essential") == "yes" || ["glibc", "libc6", "systemd", "filesystem", "linux-firmware"].contains(&p.get("name")) {
        never = Some("It's a part every system is made of. Hearth has its own.");
    }
    never = in_the_store(p.get("name")).or(never);
    if printer && menu.is_empty() && commands.is_empty() {
        never = Some("It's a printer's driver: a part of the system's printing, not an app. Most printers work in Hearth without one: Settings, Printers.");
    } else if printer {
        cant.insert("the printer's driver in it");
    }
    let depends = p.get("depends").to_string();
    if never.is_none() && menu.is_empty() && commands.is_empty() && services.is_empty() && own_services.is_empty() && size < 100_000 && (depends.contains("linux-image-") || depends.contains("-dkms")) {
        never = Some("It only brings a kernel or a driver along: a part of a system, not an app.");
    }
    let (does, not, unknown) = scripts(p);
    cant.extend(not);
    Ok(json!({"kind": p.kind, "name": p.get("name"), "version": p.get("version"), "about": p.get("about").lines().next().unwrap_or(""), "maker_says": p.get("maker"), "site": p.get("site"),
        "size": size, "needs": depends, "menu": menu, "commands": commands, "services": services, "user_services": own_services, "services_with_full_rights": full_rights, "setuid_taken_off": setuid, "cant_come": cant, "never": never,
        "scripts": {"how_many": p.scripts.len(), "hearth_does": does, "cant_tell": unknown.len(), "lines": unknown.iter().take(12).collect::<Vec<_>>()}}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_said_not_run() {
        let p = Package {
            scripts: vec![
                ("after installing".into(), "#!/bin/sh\nset -e\nif [ \"$1\" = configure ]; then\n  adduser --system x\n  frobnicate --all\n  modprobe y\nfi\n".into()),
                ("after removing".into(), "rm -rf /var/lib/x\n".into()),
            ],
            ..Default::default()
        };
        let (does, not, unknown) = scripts(&p);
        assert_eq!(does.into_iter().collect::<Vec<_>>(), ["makes an account for its service"]);
        assert_eq!(not.into_iter().collect::<Vec<_>>(), ["loads a driver"]);
        assert_eq!(unknown, ["frobnicate --all"]);
    }
}
