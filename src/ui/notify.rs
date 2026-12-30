//! A minimal `org.freedesktop.Notifications` server.
//!
//! zbus runs the D-Bus connection on its own executor thread; requests are
//! forwarded to the compositor's event loop through a calloop channel.

use std::{
    collections::HashMap,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use smithay::reexports::calloop::channel::Sender;
use tracing::{info, warn};
use zbus::{interface, object_server::SignalEmitter, zvariant::OwnedValue};

const PATH: &str = "/org/freedesktop/Notifications";

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub summary: String,
    pub body: String,
    pub icon: String,
    pub created: Instant,
    pub until: Option<Instant>,
}

pub enum NotifyEvent {
    Show(Notification),
    Close(u32),
}

struct Server {
    tx: Sender<NotifyEvent>,
    next_id: AtomicU32,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".into(), "icon-static".into()]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        _actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            self.next_id.fetch_add(1, Ordering::Relaxed)
        };
        let urgency: u8 = hints
            .get("urgency")
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(1);
        let now = Instant::now();
        let until = match expire_timeout {
            0 => None,
            t if t > 0 => Some(now + Duration::from_millis(t as u64)),
            // Critical notifications stay until dismissed.
            _ if urgency >= 2 => None,
            _ => Some(now + Duration::from_secs(6)),
        };
        let icon = if app_icon.is_empty() {
            hints
                .get("desktop-entry")
                .and_then(|v| String::try_from(v.clone()).ok())
                .unwrap_or_default()
        } else {
            app_icon
        };
        let _ = self.tx.send(NotifyEvent::Show(Notification {
            id,
            app_name,
            summary,
            body: strip_markup(&body),
            icon,
            created: now,
            until,
        }));
        id
    }

    fn close_notification(&self, id: u32) {
        let _ = self.tx.send(NotifyEvent::Close(id));
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        ("Lumen".into(), "Lumen".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }

    #[zbus(signal)]
    async fn notification_closed(emitter: &SignalEmitter<'_>, id: u32, reason: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn action_invoked(emitter: &SignalEmitter<'_>, id: u32, action_key: &str) -> zbus::Result<()>;
}

fn strip_markup(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

pub struct NotifyServer {
    conn: zbus::blocking::Connection,
}

impl NotifyServer {
    /// Claims the notification bus name; returns `None` if another daemon owns it.
    pub fn start(tx: Sender<NotifyEvent>) -> Option<NotifyServer> {
        let server = Server {
            tx,
            next_id: AtomicU32::new(1),
        };
        let conn = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.serve_at(PATH, server))
            .and_then(|b| b.build());
        let conn = match conn {
            Ok(c) => c,
            Err(err) => {
                warn!("notifications disabled, no session bus: {err}");
                return None;
            }
        };
        let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
        match conn.request_name_with_flags("org.freedesktop.Notifications", flags) {
            Ok(zbus::fdo::RequestNameReply::PrimaryOwner | zbus::fdo::RequestNameReply::AlreadyOwner) => {
                info!("notification server running");
                Some(NotifyServer { conn })
            }
            Ok(reply) => {
                info!(?reply, "another notification daemon is running; not starting ours");
                None
            }
            Err(err) => {
                warn!("could not claim notification name: {err}");
                None
            }
        }
    }

    /// Emits `NotificationClosed` (reason 2 = dismissed by user, 1 = expired).
    pub fn closed(&self, id: u32, reason: u32) {
        let Ok(iface) = self.conn.object_server().interface::<_, Server>(PATH) else {
            return;
        };
        let emitter = iface.signal_emitter().clone();
        let _ = zbus::block_on(Server::notification_closed(&emitter, id, reason));
    }

    pub fn invoked(&self, id: u32) {
        let Ok(iface) = self.conn.object_server().interface::<_, Server>(PATH) else {
            return;
        };
        let emitter = iface.signal_emitter().clone();
        let _ = zbus::block_on(Server::action_invoked(&emitter, id, "default"));
    }
}
