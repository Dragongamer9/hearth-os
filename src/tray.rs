//! The system tray: apps that register over StatusNotifierItem, and the network
//! state for the taskbar. D-Bus runs on worker threads so that a slow or hung app
//! can never stall the compositor.

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use resvg::tiny_skia::{Pixmap, PremultipliedColorU8};
use smithay::reexports::calloop::channel::Sender;
use zbus::{
    blocking::{Connection, Proxy, fdo::DBusProxy, proxy::Builder},
    message::Header,
    names::BusName,
    proxy::CacheProperties,
    zvariant::{OwnedValue, Value},
};

const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
const DEFAULT_ITEM_PATH: &str = "/StatusNotifierItem";
const MENU_INTERFACE: &str = "com.canonical.dbusmenu";
/// How deep submenus are followed. They show inline, and apps can send anything.
const MENU_DEPTH: usize = 4;
const POLL: Duration = Duration::from_secs(2);
/// The tray icon's logical size is 20, so this stays sharp at 2x scale.
const ICON_PX: i32 = 40;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum NetworkLink {
    #[default]
    None,
    Wifi,
    Ethernet,
}

#[derive(Clone)]
pub struct TrayItem {
    bus: String,
    path: String,
    pub id: String,
    /// A themed icon name, or a file path when the app ships its own icon.
    pub icon_name: String,
    pub icon: Option<Arc<Pixmap>>,
}

impl TrayItem {
    pub fn is_steam(&self) -> bool {
        self.id.eq_ignore_ascii_case("steam")
    }

    /// Whether a menu read from `bus` belongs to this item.
    pub fn owns_bus(&self, bus: &str) -> bool {
        self.bus == bus
    }

    /// Changes here need the taskbar to redraw.
    fn signature(&self) -> (&str, &str, &str, usize) {
        (&self.bus, &self.path, &self.icon_name, self.icon.as_ref().map_or(0, |i| i.data().iter().map(|b| *b as usize).sum()))
    }

    /// Asks the app to bring itself up. Falls back to launching it by name.
    pub fn activate(&self, x: i32, y: i32, events: Sender<TrayEvent>) {
        let (bus, path, id) = (self.bus.clone(), self.path.clone(), self.id.clone());
        thread::spawn(move || {
            let activated = Connection::session().and_then(|connection| {
                connection.call_method(Some(bus.as_str()), path.as_str(), Some(ITEM_INTERFACE), "Activate", &(x, y)).map(|_| ())
            });
            if activated.is_err() {
                let _ = events.send(TrayEvent::Launch(id.to_ascii_lowercase()));
            }
        });
    }

    /// Asks the app for its menu, and failing that to show one of its own.
    pub fn open_menu(&self, x: i32, y: i32, anchor: (i32, i32), events: Sender<TrayEvent>) {
        let (bus, path, id) = (self.bus.clone(), self.path.clone(), self.id.clone());
        thread::spawn(move || {
            let Ok(connection) = Connection::session() else { return };
            match read_menu(&connection, &bus, &path) {
                Some((menu, items)) if !items.is_empty() => {
                    let title = read_title(&connection, &bus, &path).unwrap_or(id);
                    let _ = events.send(TrayEvent::Menu(TrayMenu { bus, path: menu, title, items, anchor }));
                }
                _ => {
                    let _ = connection.call_method(Some(bus.as_str()), path.as_str(), Some(ITEM_INTERFACE), "ContextMenu", &(x, y));
                }
            }
        });
    }
}

/// An app's tray menu, ready to show.
pub struct TrayMenu {
    pub bus: String,
    pub path: String,
    pub title: String,
    pub items: Vec<TrayMenuItem>,
    pub anchor: (i32, i32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrayMenuItem {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
}

impl TrayMenuItem {
    /// Entries that bring up the app's main window (Steam's Store, Library, ...).
    pub fn shows_window(&self) -> bool {
        matches!(self.label.as_str(), "Store" | "Library" | "Community" | "Friends" | "Settings")
    }
}

/// Tells the app that one of its menu entries was clicked.
pub fn click_menu_item(bus: String, path: String, id: i32) {
    thread::spawn(move || {
        let Ok(connection) = Connection::session() else { return };
        let body = (id, "clicked", Value::from(""), 0u32);
        if let Err(error) = connection.call_method(Some(bus.as_str()), path.as_str(), Some(MENU_INTERFACE), "Event", &body) {
            tracing::warn!("tray menu click failed: {error}");
        }
    });
}

type MenuLayout = (i32, std::collections::HashMap<String, OwnedValue>, Vec<OwnedValue>);

fn read_title(connection: &Connection, bus: &str, path: &str) -> Option<String> {
    let title = uncached(connection, bus, path, ITEM_INTERFACE).ok()?.get_property::<String>("Title").ok()?;
    (!title.is_empty()).then_some(title)
}

fn read_menu(connection: &Connection, bus: &str, path: &str) -> Option<(String, Vec<TrayMenuItem>)> {
    let menu = uncached(connection, bus, path, ITEM_INTERFACE).ok()?.get_property::<zbus::zvariant::OwnedObjectPath>("Menu").ok()?;
    let proxy = uncached(connection, bus, menu.as_str(), MENU_INTERFACE).ok()?;
    // Not every app implements this, and those that don't still have a menu.
    let _ = proxy.call_method("AboutToShow", &(0i32));
    let (_, root): (u32, MenuLayout) = proxy.call("GetLayout", &(0i32, -1i32, Vec::<&str>::new())).ok()?;
    let mut items = Vec::new();
    flatten_menu(root, 0, &mut items);
    Some((menu.to_string(), items))
}

/// Lists a layout's entries in order. Separators and hidden entries are left out.
fn flatten_menu((_, _, children): MenuLayout, depth: usize, items: &mut Vec<TrayMenuItem>) {
    for child in children {
        let Ok((id, properties, nested)) = MenuLayout::try_from(Value::from(child)) else { continue };
        let text = |key: &str| properties.get(key).and_then(|value| <&str>::try_from(value).ok());
        let flag = |key: &str| properties.get(key).and_then(|value| bool::try_from(value).ok()).unwrap_or(true);
        if text("type") == Some("separator") || !flag("visible") {
            continue;
        }
        if !nested.is_empty() {
            if depth < MENU_DEPTH {
                flatten_menu((id, properties, nested), depth + 1, items);
            }
            continue;
        }
        let label = menu_label(text("label").unwrap_or_default());
        if !label.is_empty() {
            let enabled = flag("enabled");
            items.push(TrayMenuItem { id, label, enabled });
        }
    }
}

/// Labels mark keyboard shortcuts with `_`, and write a real underscore as `__`.
fn menu_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if chars.peek() == Some(&'_') {
            out.push('_');
            chars.next();
        }
    }
    out
}

pub enum TrayEvent {
    Items(Vec<TrayItem>),
    Network(NetworkLink),
    Launch(String),
    Menu(TrayMenu),
}

/// Keeps the watcher name owned for as long as the desktop runs.
pub struct Tray {
    _watcher: Option<Connection>,
}

struct Watcher {
    items: Arc<Mutex<Vec<(String, String)>>>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: &str, #[zbus(header)] header: Header<'_>) {
        let sender = header.sender().map(|name| name.to_string()).unwrap_or_default();
        let item = parse_service(service, &sender);
        let mut items = self.items.lock().unwrap();
        if !items.contains(&item) {
            items.push(item);
        }
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.lock().unwrap().iter().map(|(bus, path)| format!("{bus}{path}")).collect()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

/// Apps register with either a bus name or, for Ayatana's library, an object path.
fn parse_service(service: &str, sender: &str) -> (String, String) {
    if service.starts_with('/') {
        (sender.to_owned(), service.to_owned())
    } else {
        (service.to_owned(), DEFAULT_ITEM_PATH.to_owned())
    }
}

/// StatusNotifierItem pixmaps are ARGB32 in network byte order, not premultiplied.
fn argb_to_pixmap(width: i32, height: i32, argb: &[u8]) -> Option<Pixmap> {
    let (w, h) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    if argb.len() != (w as usize).checked_mul(h as usize)?.checked_mul(4)? {
        return None;
    }
    let mut pixmap = Pixmap::new(w, h)?;
    for (out, pixel) in pixmap.pixels_mut().iter_mut().zip(argb.chunks_exact(4)) {
        let a = pixel[0] as u32;
        let premultiply = |channel: u8| ((channel as u32 * a + 127) / 255) as u8;
        *out = PremultipliedColorU8::from_rgba(premultiply(pixel[1]), premultiply(pixel[2]), premultiply(pixel[3]), pixel[0])?;
    }
    Some(pixmap)
}

/// The smallest image that's still sharp, or else the largest there is.
fn best_pixmap(mut images: Vec<(i32, i32, Vec<u8>)>) -> Option<Pixmap> {
    images.sort_by_key(|(width, ..)| *width);
    let index = images.iter().position(|(width, ..)| *width >= ICON_PX).unwrap_or(images.len().checked_sub(1)?);
    let (width, height, data) = &images[index];
    argb_to_pixmap(*width, *height, data)
}

fn link_from(connection_type: &str) -> NetworkLink {
    match connection_type {
        "802-11-wireless" => NetworkLink::Wifi,
        "802-3-ethernet" | "pppoe" => NetworkLink::Ethernet,
        _ => NetworkLink::None,
    }
}

fn uncached<'a>(connection: &'a Connection, bus: &'a str, path: &'a str, interface: &'a str) -> zbus::Result<Proxy<'a>> {
    Builder::<Proxy>::new(connection)
        .destination(bus)?
        .path(path)?
        .interface(interface)?
        .cache_properties(CacheProperties::No)
        .build()
}

fn read_network(system: &Connection) -> NetworkLink {
    uncached(system, "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager")
        .and_then(|proxy| proxy.get_property::<String>("PrimaryConnectionType"))
        .map_or(NetworkLink::None, |kind| link_from(&kind))
}

fn read_item(session: &Connection, bus: &str, path: &str) -> Option<TrayItem> {
    let proxy = uncached(session, bus, path, ITEM_INTERFACE).ok()?;
    let id = proxy.get_property::<String>("Id").unwrap_or_default();
    let name = proxy.get_property::<String>("IconName").unwrap_or_default();
    let theme_path = proxy.get_property::<String>("IconThemePath").unwrap_or_default();
    let shipped = ["png", "svg"].iter().map(|extension| format!("{theme_path}/{name}.{extension}"))
        .find(|file| !theme_path.is_empty() && !name.is_empty() && std::path::Path::new(file).is_file());
    let icon = proxy.get_property::<Vec<(i32, i32, Vec<u8>)>>("IconPixmap").ok().and_then(best_pixmap);
    Some(TrayItem {
        bus: bus.to_owned(),
        path: path.to_owned(),
        id,
        icon_name: shipped.unwrap_or(name),
        icon: icon.map(Arc::new),
    })
}

fn is_owned(dbus: &DBusProxy<'_>, bus: &str) -> bool {
    BusName::try_from(bus).ok().and_then(|name| dbus.name_has_owner(name).ok()).unwrap_or(false)
}

pub fn start(events: Sender<TrayEvent>) -> Tray {
    let items = Arc::new(Mutex::new(Vec::new()));
    let watcher = zbus::blocking::connection::Builder::session()
        .and_then(|builder| builder.serve_at(WATCHER_PATH, Watcher { items: items.clone() }))
        .and_then(|builder| builder.name(WATCHER_NAME))
        .and_then(|builder| builder.build())
        .map_err(|error| tracing::warn!("system tray unavailable: {error}"))
        .ok();

    thread::spawn(move || {
        let session = Connection::session().ok();
        let dbus = session.as_ref().and_then(|connection| DBusProxy::new(connection).ok());
        let system = Connection::system().ok();
        let mut shown: Vec<TrayItem> = Vec::new();
        let mut link = None;
        loop {
            let current = system.as_ref().map_or(NetworkLink::None, read_network);
            if link != Some(current) {
                link = Some(current);
                if events.send(TrayEvent::Network(current)).is_err() {
                    return;
                }
            }
            if let (Some(session), Some(dbus)) = (&session, &dbus) {
                items.lock().unwrap().retain(|(bus, _)| is_owned(dbus, bus));
                let registered = items.lock().unwrap().clone();
                let read: Vec<_> = registered.iter().filter_map(|(bus, path)| read_item(session, bus, path)).collect();
                if read.iter().map(TrayItem::signature).ne(shown.iter().map(TrayItem::signature)) {
                    shown = read.clone();
                    if events.send(TrayEvent::Items(read)).is_err() {
                        return;
                    }
                }
            }
            thread::sleep(POLL);
        }
    });

    Tray { _watcher: watcher }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeApp {
        clicks: Arc<Mutex<Vec<(i32, i32)>>>,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl FakeApp {
        fn activate(&self, x: i32, y: i32) {
            self.clicks.lock().unwrap().push((x, y));
        }
        #[zbus(property, name = "Id")]
        fn id(&self) -> String { "fake-app".into() }
        #[zbus(property, name = "IconName")]
        fn icon_name(&self) -> String { "fake-icon".into() }
        #[zbus(property, name = "IconPixmap")]
        fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> { vec![(1, 1, vec![255, 1, 2, 3])] }
        #[zbus(property, name = "Menu")]
        fn menu(&self) -> zbus::zvariant::OwnedObjectPath {
            zbus::zvariant::ObjectPath::try_from("/Menu").unwrap().into()
        }
    }

    struct FakeMenu {
        clicked: Arc<Mutex<Vec<i32>>>,
    }

    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl FakeMenu {
        fn get_layout(&self, _parent: i32, _depth: i32, _properties: Vec<String>) -> (u32, (i32, std::collections::HashMap<String, OwnedValue>, Vec<OwnedValue>)) {
            use std::collections::HashMap;
            fn value(text: &str) -> OwnedValue { Value::from(text).try_to_owned().unwrap() }
            fn node(id: i32, properties: HashMap<String, OwnedValue>, children: Vec<OwnedValue>) -> OwnedValue {
                Value::from((id, properties, children)).try_to_owned().unwrap()
            }
            let hidden = HashMap::from([("label".to_owned(), value("Hidden")), ("visible".to_owned(), Value::from(false).try_to_owned().unwrap())]);
            let children = vec![
                node(1, HashMap::from([("label".to_owned(), value("_Settings"))]), vec![]),
                node(2, HashMap::from([("type".to_owned(), value("separator"))]), vec![]),
                node(3, hidden, vec![]),
                node(4, HashMap::from([("label".to_owned(), value("More"))]), vec![node(5, HashMap::from([("label".to_owned(), value("Inner"))]), vec![])]),
            ];
            (1, (0, HashMap::new(), children))
        }
        fn event(&self, id: i32, event: &str, _data: Value<'_>, _timestamp: u32) {
            assert_eq!(event, "clicked");
            self.clicked.lock().unwrap().push(id);
        }
    }

    #[test]
    fn menu_labels_lose_their_shortcut_marks() {
        assert_eq!(menu_label("_Settings"), "Settings");
        assert_eq!(menu_label("snake__case"), "snake_case");
        assert_eq!(menu_label("Exit Steam"), "Exit Steam");
    }

    /// Needs a private bus: dbus-run-session -- cargo test -p lumen tray_menu_end_to_end -- --ignored
    #[test]
    #[ignore]
    fn tray_menu_end_to_end() {
        let clicked = Arc::new(Mutex::new(Vec::new()));
        let app = zbus::blocking::connection::Builder::session().unwrap()
            .serve_at(DEFAULT_ITEM_PATH, FakeApp { clicks: Arc::default() }).unwrap()
            .serve_at("/Menu", FakeMenu { clicked: clicked.clone() }).unwrap()
            .build().unwrap();
        let bus = app.unique_name().unwrap().to_string();
        let host = Connection::session().unwrap();
        let (path, items) = read_menu(&host, &bus, DEFAULT_ITEM_PATH).unwrap();
        assert_eq!(path, "/Menu");
        assert_eq!(items, [
            TrayMenuItem { id: 1, label: "Settings".into(), enabled: true },
            TrayMenuItem { id: 5, label: "Inner".into(), enabled: true },
        ]);
        click_menu_item(bus, path, 1);
        for _ in 0..40 {
            if !clicked.lock().unwrap().is_empty() { break; }
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(*clicked.lock().unwrap(), [1]);
    }

    /// Needs a private bus: dbus-run-session -- cargo test -p lumen tray_end_to_end -- --ignored
    #[test]
    #[ignore]
    fn tray_end_to_end() {
        use smithay::reexports::calloop::{EventLoop, channel};
        let (tx, rx) = channel::channel::<TrayEvent>();
        let _tray = start(tx.clone());
        thread::sleep(Duration::from_millis(300));

        let clicks = Arc::new(Mutex::new(Vec::new()));
        let app = zbus::blocking::connection::Builder::session().unwrap()
            .serve_at(DEFAULT_ITEM_PATH, FakeApp { clicks: clicks.clone() }).unwrap()
            .build().unwrap();
        app.call_method(Some(WATCHER_NAME), WATCHER_PATH, Some(WATCHER_NAME), "RegisterStatusNotifierItem", &(DEFAULT_ITEM_PATH)).unwrap();

        let mut event_loop: EventLoop<Vec<TrayEvent>> = EventLoop::try_new().unwrap();
        event_loop.handle().insert_source(rx, |event, _, seen: &mut Vec<TrayEvent>| {
            if let channel::Event::Msg(event) = event { seen.push(event); }
        }).unwrap();
        let mut seen = Vec::new();
        let mut item = None;
        for _ in 0..40 {
            event_loop.dispatch(Duration::from_millis(250), &mut seen).unwrap();
            for event in seen.drain(..) {
                match event {
                    TrayEvent::Items(items) if !items.is_empty() => item = Some(items[0].clone()),
                    TrayEvent::Network(link) => println!("network on this machine: {link:?}"),
                    _ => {}
                }
            }
            if item.is_some() { break; }
        }
        let item = item.expect("the registered app should appear in the tray");
        assert_eq!(item.id, "fake-app");
        assert_eq!(item.icon_name, "fake-icon");
        assert_eq!(item.icon.as_ref().unwrap().width(), 1);

        item.activate(12, 34, tx);
        for _ in 0..20 {
            if !clicks.lock().unwrap().is_empty() { break; }
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(*clicks.lock().unwrap(), vec![(12, 34)]);

        // The item goes away when the app exits.
        drop(app);
        let mut gone = false;
        for _ in 0..40 {
            event_loop.dispatch(Duration::from_millis(250), &mut seen).unwrap();
            gone |= seen.drain(..).any(|event| matches!(event, TrayEvent::Items(items) if items.is_empty()));
            if gone { break; }
        }
        assert!(gone, "an app that exits should leave the tray");
    }

    #[test]
    fn services_register_by_name_or_path() {
        assert_eq!(parse_service("org.example.App", ":1.5"), ("org.example.App".into(), "/StatusNotifierItem".into()));
        assert_eq!(parse_service("/org/ayatana/item", ":1.5"), (":1.5".into(), "/org/ayatana/item".into()));
    }

    #[test]
    fn network_types_pick_the_right_icon() {
        assert_eq!(link_from("802-11-wireless"), NetworkLink::Wifi);
        assert_eq!(link_from("802-3-ethernet"), NetworkLink::Ethernet);
        assert_eq!(link_from(""), NetworkLink::None);
        assert_eq!(link_from("bluetooth"), NetworkLink::None);
    }

    #[test]
    fn pixmaps_convert_from_argb_and_reject_bad_sizes() {
        let pixmap = argb_to_pixmap(1, 1, &[128, 255, 0, 0]).unwrap();
        let pixel = pixmap.pixels()[0];
        assert_eq!((pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()), (128, 0, 0, 128));
        assert!(argb_to_pixmap(2, 2, &[0; 4]).is_none());
        assert!(argb_to_pixmap(-1, 1, &[0; 4]).is_none());
    }

    #[test]
    fn best_pixmap_prefers_the_smallest_sharp_size() {
        let image = |size: i32| (size, size, vec![255; (size * size * 4) as usize]);
        assert_eq!(best_pixmap(vec![image(16), image(48), image(64)]).unwrap().width(), 48);
        assert_eq!(best_pixmap(vec![image(16), image(22)]).unwrap().width(), 22);
        assert!(best_pixmap(Vec::new()).is_none());
    }
}
