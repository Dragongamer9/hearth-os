//! Built-in panel brightness through the kernel backlight, written via logind
//! (`Session.SetBrightness`) so Lumen needs no root. The level is kept per
//! display in Lumen's config and re-applied whenever that display connects.

use std::{
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        mpsc::{self, Sender},
    },
};

use tracing::{info, warn};

/// Never go fully dark: many panels switch the backlight off at 0.
pub const MIN: f32 = 0.05;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlight {
    pub name: String,
    max: u32,
}

impl Backlight {
    /// The backlight of a built-in panel. External monitors (DDC/CI) aren't
    /// supported, so they have none.
    pub fn for_connector(connector: &str) -> Option<Self> {
        let internal = ["eDP", "LVDS", "DSI"].iter().any(|p| connector.starts_with(p));
        if !internal {
            return None;
        }
        let rank = |dir: &Path| match read(&dir.join("type")).as_deref() {
            Some("firmware") => 0,
            Some("platform") => 1,
            _ => 2,
        };
        let mut devices: Vec<PathBuf> = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().map(|e| e.path()).collect();
        devices.sort_by_key(|d| rank(d));
        devices.into_iter().find_map(|dir| {
            let max = read(&dir.join("max_brightness"))?.parse().ok().filter(|m: &u32| *m > 0)?;
            Some(Self { name: dir.file_name()?.to_string_lossy().into_owned(), max })
        })
    }

    /// The current level, 0..=1.
    pub fn get(&self) -> Option<f32> {
        let raw: u32 = read(&Path::new("/sys/class/backlight").join(&self.name).join("brightness"))?.parse().ok()?;
        Some(raw as f32 / self.max as f32)
    }

    /// Sets the level (0..=1, floored at [`MIN`]) without blocking the compositor.
    pub fn set(&self, level: f32) {
        let raw = (level.clamp(MIN, 1.0) * self.max as f32).round().max(1.0) as u32;
        let _ = writer().send((self.name.clone(), raw));
    }
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// One background thread owning the system-bus connection; while a slider is
/// dragged only the newest level per device is written.
fn writer() -> &'static Sender<(String, u32)> {
    static TX: OnceLock<Sender<(String, u32)>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(String, u32)>();
        std::thread::Builder::new()
            .name("backlight".into())
            .spawn(move || {
                let conn = match zbus::blocking::Connection::system() {
                    Ok(c) => c,
                    Err(e) => return warn!(%e, "backlight: no system bus"),
                };
                let path = crate::polkit_agent::session_id(&conn)
                    .and_then(|id| {
                        conn.call_method(
                            Some("org.freedesktop.login1"),
                            "/org/freedesktop/login1",
                            Some("org.freedesktop.login1.Manager"),
                            "GetSession",
                            &(id.as_str()),
                        )
                        .ok()?
                        .body()
                        .deserialize::<zbus::zvariant::OwnedObjectPath>()
                        .ok()
                    })
                    .map(|p| p.to_string())
                    .unwrap_or_else(|| "/org/freedesktop/login1/session/auto".into());
                info!(path, "backlight writer ready");
                while let Ok(mut next) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        if newer.0 != next.0 {
                            set(&conn, &path, &next);
                        }
                        next = newer;
                    }
                    set(&conn, &path, &next);
                }
            })
            .expect("spawn backlight thread");
        tx
    })
}

fn set(conn: &zbus::blocking::Connection, path: &str, (name, raw): &(String, u32)) {
    if let Err(e) = conn.call_method(
        Some("org.freedesktop.login1"),
        path,
        Some("org.freedesktop.login1.Session"),
        "SetBrightness",
        &("backlight", name.as_str(), *raw),
    ) {
        warn!(%e, name, raw, "backlight: SetBrightness failed");
    }
}
