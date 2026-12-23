//! org.freedesktop.hostname1: this PC's name (/etc/hostname, a link to the data partition) and what kind of PC it is.
//! The name is also put in /etc/hosts, so the PC can always look itself up.

use crate::{auth, store};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::{fdo, interface, Connection};

pub const DEFAULT: &str = "hearth";
const HOSTS: &str = "/run/hearth/hosts";

/// A name other devices accept: letters, numbers and dashes, 1 to 63.
pub fn valid(n: &str) -> bool {
    !n.is_empty() && n.len() <= 63 && !n.starts_with('-') && !n.ends_with('-') && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn saved() -> Option<String> {
    let good = |t: &str| t.lines().next().is_some_and(|l| valid(l.trim()));
    store::read_checked(&store::file("hostname"), good).ok().flatten().and_then(|t| t.lines().next().map(|l| l.trim().to_string()))
}

fn current() -> String {
    store::read(std::path::Path::new("/proc/sys/kernel/hostname"))
}

fn use_name(n: &str) -> Result<(), String> {
    if unsafe { libc::sethostname(n.as_ptr() as *const libc::c_char, n.len() as _) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    hosts(n)
}

/// /etc/hosts with this name in it: made in /run and put over the system's own (read-only) one, which stays underneath.
fn hosts(n: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all("/run/hearth");
    let text = format!("127.0.0.1 localhost\n127.0.1.1 {n}\n::1 localhost ip6-localhost ip6-loopback\nff02::1 ip6-allnodes\nff02::2 ip6-allrouters\n");
    // Written in place: what's mounted over /etc/hosts is this very file.
    std::fs::write(HOSTS, text).map_err(|e| e.to_string())?;
    let mounted = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default().lines().any(|l| l.split(' ').nth(4) == Some("/etc/hosts"));
    if !mounted {
        let (a, b) = (c"/run/hearth/hosts", c"/etc/hosts");
        if unsafe { libc::mount(a.as_ptr(), b.as_ptr(), std::ptr::null(), libc::MS_BIND, std::ptr::null()) } != 0 {
            return Err(format!("/etc/hosts keeps the old name: {}", std::io::Error::last_os_error()));
        }
    }
    Ok(())
}

pub fn at_start() -> Result<(), String> {
    use_name(&saved().unwrap_or_else(|| DEFAULT.into()))
}

fn info(key: &str) -> String {
    store::pairs(&store::read(&store::file("machine-info"))).into_iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or_default()
}

fn dmi(name: &str) -> String {
    store::read(&std::path::Path::new("/sys/class/dmi/id").join(name))
}

/// laptop, desktop, handheld... from what the maker wrote in the PC (SMBIOS chassis types).
pub fn chassis(kind: &str) -> &'static str {
    match kind.trim().parse::<u32>().unwrap_or(0) {
        3 | 4 | 6 | 7 | 13 | 15 | 16 | 24 | 35 | 36 => "desktop",
        8 | 9 | 10 | 14 => "laptop",
        11 => "handset",
        17 | 23 | 25 | 28 | 29 => "server",
        30 => "tablet",
        31 | 32 => "convertible",
        _ => "",
    }
}

fn os_release(key: &str) -> String {
    store::pairs(&store::read(std::path::Path::new("/etc/os-release"))).into_iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or_default()
}

fn uname(which: usize) -> String {
    store::read(std::path::Path::new(["/proc/sys/kernel/ostype", "/proc/sys/kernel/osrelease", "/proc/sys/kernel/version"][which]))
}

pub struct Hostname;

#[interface(name = "org.freedesktop.hostname1")]
impl Hostname {
    #[zbus(property)]
    fn hostname(&self) -> String {
        current()
    }
    #[zbus(property)]
    fn static_hostname(&self) -> String {
        saved().unwrap_or_else(|| DEFAULT.into())
    }
    #[zbus(property)]
    fn pretty_hostname(&self) -> String {
        info("PRETTY_HOSTNAME")
    }
    #[zbus(property)]
    fn default_hostname(&self) -> &str {
        DEFAULT
    }
    #[zbus(property)]
    fn hostname_source(&self) -> &str {
        if saved().is_some() { "static" } else { "default" }
    }
    #[zbus(property)]
    fn icon_name(&self) -> String {
        let c = self.chassis();
        if c.is_empty() { "computer".into() } else { format!("computer-{c}") }
    }
    #[zbus(property)]
    fn chassis(&self) -> String {
        let set = info("CHASSIS");
        if set.is_empty() { chassis(&dmi("chassis_type")).into() } else { set }
    }
    #[zbus(property)]
    fn deployment(&self) -> String {
        info("DEPLOYMENT")
    }
    #[zbus(property)]
    fn location(&self) -> String {
        info("LOCATION")
    }
    #[zbus(property)]
    fn kernel_name(&self) -> String {
        uname(0)
    }
    #[zbus(property)]
    fn kernel_release(&self) -> String {
        uname(1)
    }
    #[zbus(property)]
    fn kernel_version(&self) -> String {
        uname(2)
    }
    #[zbus(property)]
    fn operating_system_pretty_name(&self) -> String {
        os_release("PRETTY_NAME")
    }
    #[zbus(property, name = "HomeURL")]
    fn home_url(&self) -> String {
        os_release("HOME_URL")
    }
    #[zbus(property)]
    fn hardware_vendor(&self) -> String {
        dmi("sys_vendor")
    }
    #[zbus(property)]
    fn hardware_model(&self) -> String {
        dmi("product_name")
    }
    #[zbus(property)]
    fn firmware_version(&self) -> String {
        dmi("bios_version")
    }

    async fn set_hostname(&self, hostname: String, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        auth::check(conn, &hdr, "org.freedesktop.hostname1.set-hostname", interactive, false).await?;
        let n = if hostname.is_empty() { self.static_hostname() } else { hostname };
        if !valid(&n) {
            return Err(fdo::Error::InvalidArgs(format!("Invalid hostname '{n}'")));
        }
        use_name(&n).map_err(fdo::Error::Failed)?;
        let _ = self.hostname_changed(&em).await;
        Ok(())
    }

    async fn set_static_hostname(&self, hostname: String, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        auth::check(conn, &hdr, "org.freedesktop.hostname1.set-static-hostname", interactive, false).await?;
        let n = if hostname.is_empty() { DEFAULT.to_string() } else { hostname };
        if !valid(&n) {
            return Err(fdo::Error::InvalidArgs(format!("Invalid static hostname '{n}'")));
        }
        store::write(&store::file("hostname"), &format!("{n}\n")).map_err(fdo::Error::Failed)?;
        use_name(&n).map_err(fdo::Error::Failed)?;
        let _ = self.static_hostname_changed(&em).await;
        let _ = self.hostname_changed(&em).await;
        Ok(())
    }

    async fn set_pretty_hostname(&self, hostname: String, interactive: bool, #[zbus(connection)] conn: &Connection, #[zbus(header)] hdr: Header<'_>, #[zbus(signal_emitter)] em: SignalEmitter<'_>) -> fdo::Result<()> {
        auth::check(conn, &hdr, "org.freedesktop.hostname1.set-machine-info", interactive, false).await?;
        if hostname.len() > 200 || hostname.chars().any(|c| c.is_control() || c == '"' || c == '\'') {
            return Err(fdo::Error::InvalidArgs("that name can't be used".into()));
        }
        let f = store::file("machine-info");
        store::write(&f, &store::with(&store::read(&f), &[("PRETTY_HOSTNAME", &hostname)])).map_err(fdo::Error::Failed)?;
        let _ = self.pretty_hostname_changed(&em).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid("Living-Room-PC") && valid("a"));
        for bad in ["", "-a", "a-", "a b", "a.b", "a\nb", &"x".repeat(64)] {
            assert!(!valid(bad), "{bad:?}");
        }
        assert_eq!((chassis("10"), chassis("3\n"), chassis("")), ("laptop", "desktop", ""));
    }
}
