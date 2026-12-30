//! BlueZ calls live on a worker; the pairing agent only accepts a device the
//! user explicitly selected in this application.
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue},
};

const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const AGENT: &str = "/org/lumen/BluetoothAgent";
type Objects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub adapters: Vec<Adapter>,
    pub devices: Vec<Device>,
    pub scan_adapter: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Adapter {
    pub path: String,
    pub name: String,
    pub powered: bool,
    pub discovering: bool,
}
#[derive(Clone, Debug)]
pub struct Device {
    pub path: String,
    pub adapter: String,
    pub name: String,
    pub address: String,
    pub paired: bool,
    pub connected: bool,
}
#[derive(Debug)]
pub enum Command {
    Refresh,
    Power(String, bool),
    Scan(String, bool),
    Connect(String),
    Pair(String),
    Disconnect(String),
}
pub enum Event {
    State(Snapshot),
    Done(Result<(), String>),
    Prompt(Prompt),
    ClearPrompt,
}
pub struct Prompt {
    pub message: String,
    pub input: Input,
    pub reply: Option<async_channel::Sender<Option<String>>>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Confirm,
    Pin,
    Passkey,
    Display,
}

fn text(p: &HashMap<String, OwnedValue>, key: &str) -> String {
    p.get(key)
        .and_then(|v| <&str>::try_from(v).ok())
        .unwrap_or("")
        .into()
}
fn flag(p: &HashMap<String, OwnedValue>, key: &str) -> bool {
    p.get(key)
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false)
}
pub fn decode(objects: Objects) -> Snapshot {
    let mut state = Snapshot::default();
    for (path, interfaces) in objects {
        if let Some(p) = interfaces.get(ADAPTER) {
            state.adapters.push(Adapter {
                path: path.to_string(),
                name: text(p, "Alias"),
                powered: flag(p, "Powered"),
                discovering: flag(p, "Discovering"),
            });
        }
        if let Some(p) = interfaces.get(DEVICE) {
            let address = text(p, "Address");
            let name = text(p, "Alias");
            let adapter = p
                .get("Adapter")
                .and_then(|v| <&ObjectPath>::try_from(v).ok())
                .map(ToString::to_string)
                .unwrap_or_default();
            state.devices.push(Device {
                path: path.to_string(),
                adapter,
                name: if name.is_empty() {
                    address.clone()
                } else {
                    name
                },
                address,
                paired: flag(p, "Paired"),
                connected: flag(p, "Connected"),
            });
        }
    }
    state.adapters.sort_by(|a, b| a.path.cmp(&b.path));
    state.devices.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then(b.paired.cmp(&a.paired))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then(a.path.cmp(&b.path))
    });
    state
}
fn proxy<'a>(c: &'a Connection, path: &'a str, iface: &'a str) -> zbus::Result<Proxy<'a>> {
    Proxy::new(c, "org.bluez", path, iface)
}
fn snapshot(c: &Connection) -> zbus::Result<Snapshot> {
    let objects: Objects =
        proxy(c, "/", "org.freedesktop.DBus.ObjectManager")?.call("GetManagedObjects", &())?;
    Ok(decode(objects))
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum AgentError {
    Rejected(String),
    Canceled(String),
    #[zbus(error)]
    ZBus(zbus::Error),
}
struct Agent {
    events: mpsc::Sender<Event>,
    expected: Arc<Mutex<Option<String>>>,
}
impl Agent {
    fn allowed(&self, device: &ObjectPath<'_>) -> Result<(), AgentError> {
        if self.expected.lock().unwrap().as_deref() == Some(device.as_str()) {
            Ok(())
        } else {
            Err(AgentError::Rejected(
                "Select this device in Bluetooth first".into(),
            ))
        }
    }
    async fn ask(
        &self,
        device: ObjectPath<'_>,
        message: String,
        input: Input,
    ) -> Result<String, AgentError> {
        self.allowed(&device)?;
        let (tx, rx) = async_channel::bounded(1);
        self.events
            .send(Event::Prompt(Prompt {
                message,
                input,
                reply: Some(tx),
            }))
            .map_err(|_| AgentError::Canceled("Window closed".into()))?;
        match rx.recv().await {
            Ok(Some(answer)) => Ok(answer),
            _ => Err(AgentError::Rejected("Pairing declined".into())),
        }
    }
}
#[zbus::interface(name = "org.bluez.Agent1")]
impl Agent {
    async fn request_pin_code(&self, device: ObjectPath<'_>) -> Result<String, AgentError> {
        self.ask(
            device,
            "Enter the PIN shown on your device".into(),
            Input::Pin,
        )
        .await
    }
    async fn request_passkey(&self, device: ObjectPath<'_>) -> Result<u32, AgentError> {
        self.ask(
            device,
            "Enter the six-digit passkey from your device".into(),
            Input::Passkey,
        )
        .await?
        .parse::<u32>()
        .ok()
        .filter(|v| *v <= 999999)
        .ok_or_else(|| AgentError::Rejected("Invalid passkey".into()))
    }
    async fn request_confirmation(
        &self,
        device: ObjectPath<'_>,
        passkey: u32,
    ) -> Result<(), AgentError> {
        self.ask(
            device,
            format!("Does {passkey:06} match the code on your device?"),
            Input::Confirm,
        )
        .await
        .map(|_| ())
    }
    async fn request_authorization(&self, device: ObjectPath<'_>) -> Result<(), AgentError> {
        self.ask(device, "Allow this device to pair?".into(), Input::Confirm)
            .await
            .map(|_| ())
    }
    fn authorize_service(&self, device: ObjectPath<'_>, _uuid: String) -> Result<(), AgentError> {
        self.allowed(&device)
    }
    fn display_pin_code(&self, device: ObjectPath<'_>, pincode: String) -> Result<(), AgentError> {
        self.allowed(&device)?;
        let _ = self.events.send(Event::Prompt(Prompt {
            message: format!("Enter PIN {pincode} on your device"),
            input: Input::Display,
            reply: None,
        }));
        Ok(())
    }
    fn display_passkey(
        &self,
        device: ObjectPath<'_>,
        passkey: u32,
        entered: u16,
    ) -> Result<(), AgentError> {
        self.allowed(&device)?;
        let _ = self.events.send(Event::Prompt(Prompt {
            message: format!("Type {passkey:06} on your device, then Enter ({entered}/6)"),
            input: Input::Display,
            reply: None,
        }));
        Ok(())
    }
    fn cancel(&self) {
        let _ = self.events.send(Event::ClearPrompt);
    }
    fn release(&self) {
        let _ = self.events.send(Event::ClearPrompt);
    }
}

pub fn cancel_pair(path: String) {
    std::thread::spawn(move || {
        if let Ok(c) = Connection::system() {
            let _ = proxy(&c, &path, DEVICE).and_then(|p| p.call::<_, _, ()>("CancelPairing", &()));
        }
    });
}

pub fn start() -> (mpsc::Sender<Command>, mpsc::Receiver<Event>) {
    let (tx, commands) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let c = zbus::blocking::connection::Builder::system()
                .and_then(|b| b.method_timeout(Duration::from_secs(120)).build())
                .map_err(|e| e.to_string())?;
            let expected = Arc::new(Mutex::new(None));
            c.object_server()
                .at(
                    AGENT,
                    Agent {
                        events: events.clone(),
                        expected: expected.clone(),
                    },
                )
                .map_err(|e| e.to_string())?;
            // Agent registration is retried for each pair, so browsing and power
            // controls continue working even when another agent is unavailable.
            let mut agent_registered = false;
            let mut discovery_owned: Option<String> = None;
            loop {
                match commands.recv_timeout(Duration::from_secs(2)) {
                    Ok(cmd) => {
                        let refresh = matches!(cmd, Command::Refresh);
                        let result = (|| -> zbus::Result<()> {
                            match cmd {
                                Command::Refresh => {}
                                Command::Power(path, powered) => {
                                    proxy(&c, &path, ADAPTER)?.set_property("Powered", powered)?
                                }
                                Command::Scan(path, enabled) => {
                                    let p = proxy(&c, &path, ADAPTER)?;
                                    if enabled {
                                        p.call::<_, _, ()>("StartDiscovery", &())?;
                                        discovery_owned = Some(path.clone());
                                    } else {
                                        p.call::<_, _, ()>("StopDiscovery", &())?;
                                        discovery_owned = None;
                                    }
                                }
                                Command::Connect(path) => {
                                    proxy(&c, &path, DEVICE)?.call::<_, _, ()>("Connect", &())?
                                }
                                Command::Disconnect(path) => {
                                    proxy(&c, &path, DEVICE)?.call::<_, _, ()>("Disconnect", &())?
                                }
                                Command::Pair(path) => {
                                    if !agent_registered {
                                        proxy(&c, "/org/bluez", "org.bluez.AgentManager1")?
                                            .call::<_, _, ()>(
                                                "RegisterAgent",
                                                &(ObjectPath::try_from(AGENT)?, "KeyboardDisplay"),
                                            )?;
                                        agent_registered = true;
                                    }
                                    let p = proxy(&c, &path, DEVICE)?;
                                    *expected.lock().unwrap() = Some(path.clone());
                                    let paired = p
                                        .call::<_, _, ()>("Pair", &())
                                        .and_then(|()| p.call::<_, _, ()>("Connect", &()));
                                    *expected.lock().unwrap() = None;
                                    let _ = events.send(Event::ClearPrompt);
                                    paired?;
                                }
                            }
                            Ok(())
                        })();
                        if !refresh {
                            let _ = events.send(Event::Done(result.map_err(|e| e.to_string())));
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                match snapshot(&c) {
                    Ok(mut s) => {
                        if discovery_owned.as_ref().is_some_and(|path| {
                            !s.adapters
                                .iter()
                                .any(|a| &a.path == path && a.powered && a.discovering)
                        }) {
                            discovery_owned = None;
                        }
                        s.scan_adapter = discovery_owned.clone();
                        if events.send(Event::State(s)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = events.send(Event::Done(Err(e.to_string())));
                    }
                }
            }
            if let Some(path) = discovery_owned {
                let _ = proxy(&c, &path, ADAPTER)
                    .and_then(|p| p.call::<_, _, ()>("StopDiscovery", &()));
            }
            Ok(())
        })();
        if let Err(e) = result {
            let _ = events.send(Event::Done(Err(e)));
        }
    });
    let _ = tx.send(Command::Refresh);
    (tx, rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    #[test]
    #[ignore = "read-only smoke test requiring the host BlueZ system service"]
    fn host_snapshot_is_read_only() {
        let connection = Connection::system().expect("connect to system D-Bus");
        let state = snapshot(&connection).expect("read BlueZ ObjectManager snapshot");
        println!(
            "BlueZ snapshot: {} adapters, {} devices ({} paired, {} connected)",
            state.adapters.len(),
            state.devices.len(),
            state.devices.iter().filter(|device| device.paired).count(),
            state
                .devices
                .iter()
                .filter(|device| device.connected)
                .count()
        );
    }

    fn props(name: &str, connected: bool) -> HashMap<String, OwnedValue> {
        HashMap::from([
            ("Alias".into(), Value::from(name).try_to_owned().unwrap()),
            ("Connected".into(), OwnedValue::from(connected)),
        ])
    }
    #[test]
    fn decodes_defaults_and_sorts_connected_first() {
        let objects = HashMap::from([
            (
                OwnedObjectPath::try_from("/org/bluez/hci0/dev_a").unwrap(),
                HashMap::from([(DEVICE.into(), props("Alpha", false))]),
            ),
            (
                OwnedObjectPath::try_from("/org/bluez/hci0/dev_z").unwrap(),
                HashMap::from([(DEVICE.into(), props("Zebra", true))]),
            ),
        ]);
        let s = decode(objects);
        assert_eq!(s.devices[0].name, "Zebra");
        assert!(!s.devices[1].paired);
        assert!(s.adapters.is_empty());
    }
    #[test]
    fn decodes_typed_adapter_path_and_address_fallback() {
        let adapter = OwnedObjectPath::try_from("/org/bluez/hci0").unwrap();
        let mut device = props("", false);
        device.insert(
            "Adapter".into(),
            Value::from(adapter.clone()).try_to_owned().unwrap(),
        );
        device.insert(
            "Address".into(),
            Value::from("01:23:45:67:89:AB").try_to_owned().unwrap(),
        );
        let state = decode(HashMap::from([
            (
                adapter,
                HashMap::from([(
                    ADAPTER.into(),
                    HashMap::from([("Powered".into(), OwnedValue::from(true))]),
                )]),
            ),
            (
                OwnedObjectPath::try_from("/org/bluez/hci0/dev_a").unwrap(),
                HashMap::from([(DEVICE.into(), device)]),
            ),
        ]));
        assert_eq!(state.devices[0].adapter, "/org/bluez/hci0");
        assert_eq!(state.devices[0].name, "01:23:45:67:89:AB");
        assert!(state.adapters[0].powered);
        assert!(!state.adapters[0].discovering);
    }
    #[test]
    fn unsolicited_pairing_is_rejected() {
        let (events, _) = mpsc::channel();
        let agent = Agent {
            events,
            expected: Arc::new(Mutex::new(Some("/chosen".into()))),
        };
        assert!(
            agent
                .allowed(&ObjectPath::try_from("/other").unwrap())
                .is_err()
        );
        assert!(
            agent
                .allowed(&ObjectPath::try_from("/chosen").unwrap())
                .is_ok()
        );
    }
}
