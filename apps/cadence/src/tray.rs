//! Cadence in the system tray, the way Spotify lives there: closing the window
//! keeps the music playing, and the tray icon brings it back or controls playback.
//! It is a StatusNotifierItem with a dbusmenu menu. The session bus name
//! `org.lumen.Cadence` keeps Cadence to one instance: launching it again shows
//! the window that is already running.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};

use zbus::{
    blocking::{Connection, fdo::DBusProxy},
    fdo::{RequestNameFlags, RequestNameReply},
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

const APP_NAME: &str = "org.lumen.Cadence";
const APP_PATH: &str = "/org/lumen/Cadence";
const ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_PATH: &str = "/MenuBar";
const ICON_NAME: &str = "lumen-cadence-symbolic";

/// Five equalizer bars, like the app icon, as one white shape the taskbar tints.
const GLYPH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><g fill="#fff"><rect x="1.5" y="8" width="3" height="8" rx="1.5"/><rect x="6" y="5" width="3" height="14" rx="1.5"/><rect x="10.5" y="2" width="3" height="20" rx="1.5"/><rect x="15" y="6" width="3" height="12" rx="1.5"/><rect x="19.5" y="9" width="3" height="6" rx="1.5"/></g></svg>"##;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A click on the tray icon: show the window, or hide it when shown.
    Toggle,
    Show,
    PlayPause,
    Next,
    Previous,
    Quit,
}

/// What the tray menu shows; the app keeps it up to date.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub hidden: bool,
    pub playing: bool,
    pub has_track: bool,
    /// "Song · Artist", or empty.
    pub now_playing: String,
}

type Act = Arc<dyn Fn(Action) + Send + Sync>;

/// Cadence's hold on the session bus.
pub struct Tray {
    connection: Option<Connection>,
    status: Arc<Mutex<Status>>,
    /// A tray host has accepted the icon, so closing the window can hide it.
    shown: Arc<AtomicBool>,
}

/// Claims the single-instance name. `None` means Cadence is already running
/// and has been asked to show its window, so this process should exit.
pub fn claim() -> Option<Tray> {
    let empty = Tray { connection: None, status: Default::default(), shown: Default::default() };
    if std::env::var_os("CADENCE_NO_TRAY").is_some() {
        return Some(empty);
    }
    let Ok(connection) = Connection::session() else { return Some(empty) };
    let Ok(dbus) = DBusProxy::new(&connection) else { return Some(empty) };
    match dbus.request_name(APP_NAME.try_into().unwrap(), RequestNameFlags::DoNotQueue.into()) {
        Ok(RequestNameReply::PrimaryOwner) | Ok(RequestNameReply::AlreadyOwner) => {
            Some(Tray { connection: Some(connection), ..empty })
        }
        Ok(_) => {
            let shown = connection.call_method(Some(APP_NAME), APP_PATH, Some(APP_NAME), "Show", &());
            if shown.is_ok() { None } else { Some(empty) }
        }
        Err(_) => Some(empty),
    }
}

impl Tray {
    /// Serves the tray icon and its menu, and keeps it registered with the
    /// taskbar (which may start later, or restart).
    pub fn start(&self, act: impl Fn(Action) + Send + Sync + 'static) {
        let Some(connection) = self.connection.clone() else { return };
        let act: Act = Arc::new(act);
        let dir = crate::library::data_dir().join("tray");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(format!("{ICON_NAME}.svg")), GLYPH);
        let item = Item { act: act.clone(), status: self.status.clone(), icon_dir: dir.to_string_lossy().into_owned() };
        let menu = Menu { act: act.clone(), status: self.status.clone(), revision: AtomicU32::new(1) };
        let served = {
            let server = connection.object_server();
            server.at(ITEM_PATH, item).is_ok() && server.at(MENU_PATH, menu).is_ok() && server.at(APP_PATH, Remote { act }).is_ok()
        };
        if !served {
            return;
        }
        let shown = self.shown.clone();
        thread::spawn(move || {
            let me = connection.unique_name().map(|n| n.to_string()).unwrap_or_default();
            loop {
                let listed = connection
                    .call_method(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", Some("org.freedesktop.DBus.Properties"), "Get", &("org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems"))
                    .ok()
                    .and_then(|reply| reply.body().deserialize::<Value>().ok().and_then(|v| Vec::<String>::try_from(v).ok()))
                    .is_some_and(|items| items.iter().any(|i| i.starts_with(&me) || i.starts_with(APP_NAME)));
                let registered = listed
                    || connection
                        .call_method(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", Some("org.kde.StatusNotifierWatcher"), "RegisterStatusNotifierItem", &(APP_NAME,))
                        .is_ok();
                shown.store(registered, Ordering::Relaxed);
                thread::sleep(Duration::from_secs(3));
            }
        });
    }

    /// Whether the window can close to the tray rather than quit.
    pub fn available(&self) -> bool {
        self.shown.load(Ordering::Relaxed)
    }

    pub fn update(&self, status: Status) {
        let mut current = self.status.lock().unwrap();
        if *current != status {
            *current = status;
        }
    }
}

/// Lets a second launch of Cadence show this one.
struct Remote {
    act: Act,
}

#[zbus::interface(name = "org.lumen.Cadence")]
impl Remote {
    fn show(&self) {
        (self.act)(Action::Show);
    }
}

struct Item {
    act: Act,
    status: Arc<Mutex<Status>>,
    icon_dir: String,
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, _x: i32, _y: i32) {
        (self.act)(Action::Toggle);
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        (self.act)(Action::PlayPause);
    }
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(property)]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }
    #[zbus(property)]
    fn id(&self) -> String {
        "lumen-cadence".into()
    }
    /// Shown as the tray menu's heading.
    #[zbus(property)]
    fn title(&self) -> String {
        let status = self.status.lock().unwrap();
        if status.now_playing.is_empty() { "Cadence".into() } else { status.now_playing.clone() }
    }
    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }
    #[zbus(property)]
    fn icon_name(&self) -> String {
        ICON_NAME.into()
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> String {
        self.icon_dir.clone()
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
        Vec::new()
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<(i32, i32, Vec<u8>)>, String, String) {
        (String::new(), Vec::new(), "Cadence".into(), self.status.lock().unwrap().now_playing.clone())
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        ObjectPath::try_from(MENU_PATH).unwrap().into()
    }
}

const SHOW: i32 = 1;
const PLAY: i32 = 2;
const NEXT: i32 = 3;
const PREVIOUS: i32 = 4;
const QUIT: i32 = 6;

type Layout = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

fn value(v: impl Into<Value<'static>>) -> OwnedValue {
    v.into().try_to_owned().unwrap()
}

fn entry(id: i32, label: &str, enabled: bool) -> OwnedValue {
    let props = HashMap::from([("label".to_owned(), value(label.to_owned())), ("enabled".to_owned(), value(enabled))]);
    value((id, props, Vec::<OwnedValue>::new()))
}

struct Menu {
    act: Act,
    status: Arc<Mutex<Status>>,
    revision: AtomicU32,
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, _parent: i32, _depth: i32, _properties: Vec<String>) -> (u32, Layout) {
        let s = self.status.lock().unwrap().clone();
        let separator = value((5i32, HashMap::from([("type".to_owned(), value("separator"))]), Vec::<OwnedValue>::new()));
        let children = vec![
            entry(SHOW, if s.hidden { "Show Cadence" } else { "Hide Cadence" }, true),
            entry(PLAY, if s.playing { "Pause" } else { "Play" }, true),
            entry(NEXT, "Next", s.has_track),
            entry(PREVIOUS, "Previous", s.has_track),
            separator,
            entry(QUIT, "Quit Cadence", true),
        ];
        // A new revision each time: the labels follow playback.
        (self.revision.fetch_add(1, Ordering::Relaxed), (0, HashMap::new(), children))
    }

    fn get_group_properties(&self, _ids: Vec<i32>, _properties: Vec<String>) -> Vec<(i32, HashMap<String, OwnedValue>)> {
        Vec::new()
    }

    fn event(&self, id: i32, event: &str, _data: Value<'_>, _timestamp: u32) {
        if event != "clicked" {
            return;
        }
        let action = match id {
            SHOW => Action::Toggle,
            PLAY => Action::PlayPause,
            NEXT => Action::Next,
            PREVIOUS => Action::Previous,
            QUIT => Action::Quit,
            _ => return,
        };
        (self.act)(action);
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn status(&self) -> String {
        "normal".into()
    }
    #[zbus(property)]
    fn text_direction(&self) -> String {
        "ltr".into()
    }
}
