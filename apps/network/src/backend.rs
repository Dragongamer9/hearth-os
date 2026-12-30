//! NetworkManager system-bus access. Only the worker thread calls this module.
use std::{collections::HashMap, time::Duration};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedObjectPath, OwnedValue, Str},
};
use zeroize::Zeroizing;

const NM: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
type Settings = HashMap<String, HashMap<String, OwnedValue>>;
type Result<T> = std::result::Result<T, zbus::Error>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    Open,
    Personal,
    Sae,
    Unsupported,
}
impl Security {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Personal => "WPA/WPA2 Personal",
            Self::Sae => "WPA3 Personal",
            Self::Unsupported => "Enterprise / unsupported security",
        }
    }
    pub fn password(self) -> bool {
        matches!(self, Self::Personal | Self::Sae)
    }
}
pub fn security(flags: u32, wpa: u32, rsn: u32) -> Security {
    let sec = wpa | rsn;
    if sec & 0x100 != 0 {
        Security::Personal
    } else if sec & 0x400 != 0 {
        Security::Sae
    } else if flags & 1 == 0 && sec == 0 {
        Security::Open
    } else {
        Security::Unsupported
    }
}
#[derive(Clone, Debug)]
pub struct Network {
    pub name: String,
    pub ssid: Vec<u8>,
    pub hidden: bool,
    pub device: String,
    pub ap: String,
    pub strength: u8,
    pub security: Security,
    pub saved: Option<String>,
    pub connected: bool,
    pub connecting: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub enabled: bool,
    pub hardware: bool,
    pub devices: usize,
    pub last_scan: i64,
    pub scanning: bool,
    pub networks: Vec<Network>,
    pub saved: Vec<(String, String)>,
    pub status: String,
    pub warning: Option<String>,
}
pub enum Command {
    Refresh,
    Scan,
    Enable(bool),
    Connect(Network, Zeroizing<String>, bool),
    Saved(String),
    Disconnect(String),
}

pub struct Backend {
    conn: Connection,
}
impl Backend {
    pub fn new() -> Result<Self> {
        Ok(Self {
            conn: zbus::blocking::connection::Builder::system()?
                .method_timeout(Duration::from_secs(20))
                .build()?,
        })
    }
    fn proxy<'a>(&'a self, path: &'a str, interface: &'a str) -> Result<Proxy<'a>> {
        Proxy::new(&self.conn, NM, path, interface)
    }
    fn root(&self) -> Result<Proxy<'_>> {
        self.proxy(ROOT, NM)
    }
    fn devices(&self) -> Result<Vec<OwnedObjectPath>> {
        self.root()?.call("GetDevices", &())
    }
    fn wifi_devices(&self) -> Result<Vec<OwnedObjectPath>> {
        let mut out = Vec::new();
        for path in self.devices()? {
            if self
                .proxy(path.as_str(), "org.freedesktop.NetworkManager.Device")?
                .get_property::<u32>("DeviceType")?
                == 2
            {
                out.push(path);
            }
        }
        Ok(out)
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        let root = self.root()?;
        let mut s = Snapshot {
            enabled: root.get_property("WirelessEnabled")?,
            hardware: root.get_property("WirelessHardwareEnabled")?,
            last_scan: -1,
            ..Default::default()
        };
        let connectivity: u32 = root.get_property("Connectivity")?;
        s.status = match connectivity {
            2 => "Sign-in required — open a browser to complete network login",
            3 => "Limited internet connectivity",
            4 => "Internet available",
            _ => "No verified internet connection",
        }
        .into();
        let mut profiles = Vec::new();
        let settings = self.proxy(
            "/org/freedesktop/NetworkManager/Settings",
            "org.freedesktop.NetworkManager.Settings",
        )?;
        match settings.call::<_, _, Vec<OwnedObjectPath>>("ListConnections", &()) {
            Ok(paths) => {
                for path in paths {
                    let result = self
                        .proxy(
                            path.as_str(),
                            "org.freedesktop.NetworkManager.Settings.Connection",
                        )?
                        .call::<_, _, Settings>("GetSettings", &());
                    match result {
                        Ok(mut data) => {
                            let Some(mut wireless) = data.remove("802-11-wireless") else {
                                continue;
                            };
                            let Some(ssid) = wireless
                                .remove("ssid")
                                .and_then(|v| Vec::<u8>::try_from(v).ok())
                            else {
                                continue;
                            };
                            let name = data
                                .get_mut("connection")
                                .and_then(|c| c.remove("id"))
                                .and_then(|v| String::try_from(v).ok())
                                .unwrap_or_else(|| display_ssid(&ssid));
                            let sec = data
                                .get("802-11-wireless-security")
                                .and_then(|v| v.get("key-mgmt"))
                                .and_then(|v| <&str>::try_from(v).ok())
                                .unwrap_or("");
                            let kind = match sec {
                                "" => Security::Open,
                                "wpa-psk" => Security::Personal,
                                "sae" => Security::Sae,
                                _ => Security::Unsupported,
                            };
                            s.saved.push((name, path.to_string()));
                            profiles.push((ssid, kind, path.to_string()));
                        }
                        Err(_) => s.warning = Some(
                            "Some saved profiles could not be read (permission denied or removed)."
                                .into(),
                        ),
                    }
                }
            }
            Err(_) => s.warning = Some("Saved connections are unavailable.".into()),
        }
        let devices = self.wifi_devices()?;
        s.devices = devices.len();
        for device in devices {
            let wireless = self.proxy(
                device.as_str(),
                "org.freedesktop.NetworkManager.Device.Wireless",
            )?;
            s.last_scan = s.last_scan.max(wireless.get_property::<i64>("LastScan")?);
            let active: OwnedObjectPath = wireless.get_property("ActiveAccessPoint")?;
            let state: u32 = self
                .proxy(device.as_str(), "org.freedesktop.NetworkManager.Device")?
                .get_property("State")?;
            if state == 120 {
                s.warning = Some(
                    "Wi-Fi connection failed. Check the password, signal, and access point.".into(),
                );
            }
            let paths: Vec<OwnedObjectPath> = wireless.call("GetAllAccessPoints", &())?;
            for path in paths {
                let ap = self.proxy(path.as_str(), "org.freedesktop.NetworkManager.AccessPoint")?;
                let info = (|| -> Result<Network> {
                    let ssid: Vec<u8> = ap.get_property("Ssid")?;
                    let security = security(
                        ap.get_property("Flags")?,
                        ap.get_property("WpaFlags")?,
                        ap.get_property("RsnFlags")?,
                    );
                    let saved = profiles
                        .iter()
                        .find(|(id, kind, _)| *id == ssid && *kind == security)
                        .map(|(_, _, path)| path.clone());
                    Ok(Network {
                        name: if ssid.is_empty() { "Hidden network".into() } else { display_ssid(&ssid) },
                        hidden: ssid.is_empty(),
                        ssid,
                        device: device.to_string(),
                        ap: path.to_string(),
                        strength: ap.get_property("Strength")?,
                        security,
                        saved,
                        connected: active == path && state == 100,
                        connecting: active == path && (40..100).contains(&state),
                    })
                })();
                match info {
                    Ok(n) => s.networks.push(n),
                    Err(_) => s.warning = Some("Some access points changed while scanning; refreshing the list.".into()),
                }
            }
        }
        s.networks.sort_by(|a, b| {
            b.connected
                .cmp(&a.connected)
                .then(b.strength.cmp(&a.strength))
                .then(a.name.cmp(&b.name))
        });
        let mut seen = std::collections::HashSet::new();
        s.networks
            .retain(|n| seen.insert((n.ssid.clone(), n.security as u8, if n.hidden { n.ap.clone() } else { String::new() })));
        s.saved.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(s)
    }
    pub fn action(&self, command: Command) -> Result<()> {
        match command {
            Command::Refresh => {}
            Command::Enable(on) => self.root()?.set_property("WirelessEnabled", on)?,
            Command::Scan => {
                for device in self.wifi_devices()? {
                    self.proxy(
                        device.as_str(),
                        "org.freedesktop.NetworkManager.Device.Wireless",
                    )?
                    .call::<_, _, ()>("RequestScan", &(HashMap::<String, OwnedValue>::new(),))?;
                }
            }
            Command::Disconnect(device) => self
                .proxy(&device, "org.freedesktop.NetworkManager.Device")?
                .call::<_, _, ()>("Disconnect", &())?,
            Command::Saved(profile) => {
                let _: OwnedObjectPath = self.root()?.call(
                    "ActivateConnection",
                    &(
                        OwnedObjectPath::try_from(profile)?,
                        OwnedObjectPath::try_from("/")?,
                        OwnedObjectPath::try_from("/")?,
                    ),
                )?;
            }
            Command::Connect(n, password, remember) => {
                let device = OwnedObjectPath::try_from(n.device)?;
                let ap = OwnedObjectPath::try_from(n.ap)?;
                if let Some(profile) = n.saved {
                    let _: OwnedObjectPath = self.root()?.call(
                        "ActivateConnection",
                        &(OwnedObjectPath::try_from(profile)?, device, ap),
                    )?;
                } else {
                    let mut settings = Settings::new();
                    settings.insert(
                        "connection".into(),
                        HashMap::from([
                            ("id".into(), string(&n.name)),
                            ("type".into(), string("802-11-wireless")),
                        ]),
                    );
                    let mut wifi = HashMap::new();
                    wifi.insert(
                        "ssid".into(),
                        OwnedValue::try_from(zbus::zvariant::Array::from(n.ssid))?,
                    );
                    if n.hidden { wifi.insert("hidden".into(), OwnedValue::from(true)); }
                    settings.insert("802-11-wireless".into(), wifi);
                    if n.security.password() {
                        settings.insert(
                            "802-11-wireless-security".into(),
                            HashMap::from([
                                (
                                    "key-mgmt".into(),
                                    string(if n.security == Security::Sae {
                                        "sae"
                                    } else {
                                        "wpa-psk"
                                    }),
                                ),
                                ("psk".into(), string(&password)),
                            ]),
                        );
                    }
                    let options = HashMap::from([(
                        "persist".to_string(),
                        string(profile_persistence(remember)),
                    )]);
                    let _: (
                        OwnedObjectPath,
                        OwnedObjectPath,
                        HashMap<String, OwnedValue>,
                    ) = self.root()?.call(
                        "AddAndActivateConnection2",
                        &(settings, device, ap, options),
                    )?;
                }
            }
        }
        Ok(())
    }
}
pub fn profile_persistence(remember: bool) -> &'static str {
    if remember { "disk" } else { "volatile" }
}
fn string(s: &str) -> OwnedValue {
    OwnedValue::from(Str::from(s.to_owned()))
}
pub fn display_ssid(ssid: &[u8]) -> String {
    String::from_utf8_lossy(ssid)
        .chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect()
}
pub fn valid_password(security: Security, text: &str) -> bool {
    match security {
        Security::Personal => {
            (8..=63).contains(&text.len())
                || (text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit()))
        }
        Security::Sae => !text.is_empty() && text.len() <= 63,
        _ => text.is_empty(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "read-only smoke test requiring the host NetworkManager system service"]
    fn host_snapshot_is_read_only() {
        let snapshot = Backend::new()
            .expect("system bus")
            .snapshot()
            .expect("NetworkManager snapshot");
        println!(
            "Wi-Fi adapters: {}, visible networks: {}, Wi-Fi profiles: {}",
            snapshot.devices,
            snapshot.networks.len(),
            snapshot.saved.len()
        );
    }
    #[test]
    fn maps_security_without_treating_enterprise_as_open() {
        assert_eq!(security(0, 0, 0), Security::Open);
        assert_eq!(security(1, 0, 0x100), Security::Personal);
        assert_eq!(security(1, 0, 0x400), Security::Sae);
        assert_eq!(security(1, 0, 0x200), Security::Unsupported);
        assert_eq!(security(1, 0, 0), Security::Unsupported);
        assert_eq!(security(0, 0, 0x800), Security::Unsupported);
    }
    #[test]
    fn maps_remember_choice_to_networkmanager_persistence() {
        assert_eq!(profile_persistence(true), "disk");
        assert_eq!(profile_persistence(false), "volatile");
    }
    #[test]
    fn validates_personal_credentials() {
        assert!(!valid_password(Security::Personal, "short"));
        assert!(valid_password(Security::Personal, "password"));
        assert!(valid_password(Security::Personal, &"a".repeat(64)));
        assert!(!valid_password(Security::Personal, &"z".repeat(64)));
        assert!(valid_password(Security::Sae, "a"));
        assert!(!valid_password(Security::Sae, ""));
    }
    #[test]
    fn untrusted_ssids_cannot_inject_controls() {
        assert_eq!(display_ssid(b"cafe\n\0"), "cafe��");
    }
}
