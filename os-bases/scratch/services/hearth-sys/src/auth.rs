//! Who may change what. Root always may. For anyone else polkit decides, when it's on the bus (it knows who's at the
//! screen and asks for a password when it should). Without polkit only what's harmless is allowed (`wheel_ok`), and only
//! to the PC's administrators.

use zbus::message::Header;
use zbus::zvariant::Value;
use zbus::{fdo, Connection};

pub fn group_id(name: &str) -> Option<u32> {
    let t = std::fs::read_to_string("/etc/group").ok()?;
    t.lines().find_map(|l| {
        let mut f = l.split(':');
        (f.next() == Some(name)).then(|| f.nth(1)?.parse().ok())?
    })
}

fn in_group(uid: u32, group: &str) -> bool {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let Some(user) = passwd.lines().find(|l| l.split(':').nth(2).and_then(|u| u.parse::<u32>().ok()) == Some(uid)).and_then(|l| l.split(':').next().map(str::to_string)) else { return false };
    let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
    groups.lines().any(|l| {
        let f: Vec<&str> = l.split(':').collect();
        f.first() == Some(&group) && f.get(3).is_some_and(|m| m.split(',').any(|x| x == user))
    })
}

pub async fn sender_uid(conn: &Connection, hdr: &Header<'_>) -> fdo::Result<u32> {
    let sender = hdr.sender().ok_or_else(|| fdo::Error::AccessDenied("nobody asked".into()))?.to_owned();
    fdo::DBusProxy::new(conn).await?.get_connection_unix_user(sender.into()).await
}

pub async fn sender_pid(conn: &Connection, hdr: &Header<'_>) -> fdo::Result<u32> {
    let sender = hdr.sender().ok_or_else(|| fdo::Error::AccessDenied("nobody asked".into()))?.to_owned();
    fdo::DBusProxy::new(conn).await?.get_connection_unix_process_id(sender.into()).await
}

/// May the one who sent this do `action`? `ask`: polkit may put a password question on the screen.
pub async fn check(conn: &Connection, hdr: &Header<'_>, action: &str, ask: bool, wheel_ok: bool) -> fdo::Result<()> {
    let uid = sender_uid(conn, hdr).await?;
    if uid == 0 {
        return Ok(());
    }
    let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
    let bus = fdo::DBusProxy::new(conn).await?;
    let polkit = "org.freedesktop.PolicyKit1";
    let there = bus.name_has_owner(polkit.try_into().map_err(|_| fdo::Error::Failed("polkit".into()))?).await.unwrap_or(false)
        || bus.list_activatable_names().await.map(|n| n.iter().any(|x| x.as_str() == polkit)).unwrap_or(false);
    if there {
        let mut subject = std::collections::HashMap::new();
        subject.insert("name", Value::from(sender));
        let details: std::collections::HashMap<&str, &str> = Default::default();
        let r = conn
            .call_method(Some(polkit), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"), "CheckAuthorization", &(("system-bus-name", subject), action, details, if ask { 1u32 } else { 0u32 }, ""))
            .await;
        match r.and_then(|m| m.body().deserialize::<(bool, bool, std::collections::HashMap<String, String>)>()) {
            Ok((true, _, _)) => return Ok(()),
            // ("Not authorized": the words Hearth Disks knows from udisks.)
            Ok((_, _, d)) if d.contains_key("polkit.dismissed") => return Err(fdo::Error::AccessDenied("Not authorized: cancelled".into())),
            Ok(_) => return Err(fdo::Error::AccessDenied("Not authorized: an administrator's password is needed".into())),
            Err(e) => eprintln!("polkit didn't answer about {action}: {e}"),
        }
    }
    if wheel_ok && in_group(uid, "wheel") {
        return Ok(());
    }
    Err(fdo::Error::AccessDenied("Not authorized: an administrator is needed".into()))
}
