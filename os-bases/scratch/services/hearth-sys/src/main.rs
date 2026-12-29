//! hearth-sys: the small system services a desktop needs, in one program for Hearth from scratch. What systemd's
//! timedated, localed and hostnamed, power-profiles-daemon, rtkit, udisks and ufw do on Hearth OS (Debian), answering to
//! the same names, so Hearth's Settings, Files and Mantel work here unchanged.
//!
//!   hearth-sys serve               the service (root): timedate1, locale1, hostname1, PowerProfiles, RealtimeKit1,
//!                                  UDisks2 and Hearth's own fun.hearth.System1 on the system's message bus
//!   hearth-sys run USER CAPS -- PROGRAM ...   starts a program as USER with only those rights (rights.rs)
//!   hearth-sys wait-for SOCKET -- PROGRAM ...  starts a program when somebody talks to its socket (ondemand.rs)
//!   hearth-sys plugged KIND PLACE  udev: a Thunderbolt or USB device was plugged in (plugged.rs)
//!   hearth-sys share-name PIDFILE  this PC's name on the home network while it shares folders (mdns.rs)
//!   timedatectl, localectl, hostnamectl, powerprofilesctl, brightnessctl, udisksctl, ufw, busctl,
//!   resolvectl, avahi-browse, hearth-find (CUPS's printer finder)
//!                                  the tools Settings and Mantel call: the same program by another name (cli.rs...)
//!
//! What a person chose is in /etc and /var/lib/hearth/system, both kept on the data partition, so both system slots share
//! it. Files are written whole or not at all, with the one before kept
//! (.bak); one that can't be read is never replaced by defaults.

mod auth;
mod busctl;
mod cli;
mod drives;
mod firewall;
mod format;
mod hostname;
mod locale;
mod mdns;
mod ondemand;
mod plugged;
mod power;
mod realtime;
mod rights;
mod smart;
mod store;
mod told;
mod timedate;

fn main() {
    // The bus is in /run (the usual default, /var/run, may not lead there yet this early).
    if std::env::var_os("DBUS_SYSTEM_BUS_ADDRESS").is_none() {
        std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/run/dbus/system_bus_socket");
    }
    let args: Vec<String> = std::env::args().collect();
    let name = args.first().and_then(|a| a.rsplit('/').next()).unwrap_or("").to_string();
    // `hearth-sys ufw ...` is the same as `ufw ...`.
    let (name, rest) = if name.starts_with("hearth-sys") { (args.get(1).cloned().unwrap_or_default(), args.get(2..).unwrap_or(&[]).to_vec()) } else { (name, args[1..].to_vec()) };
    let r = match name.as_str() {
        "serve" => {
            let mut log = hearth_log::begin("hearth-sys", "");
            let r = serve();
            log.ends(r.as_ref().err().map_or("", |e| e));
            r
        }
        "run" => rights::run(&rest),
        "timedatectl" => cli::timedatectl(&rest),
        "localectl" => cli::localectl(&rest),
        "hostnamectl" => cli::hostnamectl(&rest),
        "powerprofilesctl" => cli::powerprofilesctl(&rest),
        "brightnessctl" => cli::brightnessctl(&rest),
        "udisksctl" => cli::udisksctl(&rest),
        "ufw" => firewall::command(&rest),
        "busctl" => busctl::command(&rest),
        "resolvectl" => cli::resolvectl(&rest),
        "avahi-browse" => mdns::avahi_browse(&rest),
        "hearth-find" => mdns::cups_backend(&rest),
        "share-name" => mdns::share_name(&rest),
        "pretend-printer" => mdns::pretend(&rest),
        "wait-for" => ondemand::wait_for(&rest),
        "plugged" => plugged::plugged(&rest),
        _ => Err("usage: hearth-sys serve | run USER CAPS -- PROGRAM... | timedatectl | localectl | hostnamectl | powerprofilesctl | brightnessctl | udisksctl | ufw | busctl".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn serve() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("hearth-sys serve runs as root".into());
    }
    let _ = std::fs::create_dir_all(store::DIR);
    // This PC's name first: it's shown and used from the start. Each piece says what went wrong and the rest go on.
    for (what, r) in [("the PC's name", hostname::at_start()), ("the clock", timedate::at_start()), ("the power mode", power::at_start()), ("the radio switch", radios())] {
        if let Err(e) = r {
            eprintln!("{what}: {e}");
        }
    }
    let conn = (0..100)
        .find_map(|_| match zbus::blocking::Connection::system() {
            Ok(c) => Some(c),
            Err(_) => {
                std::thread::sleep(std::time::Duration::from_millis(200));
                None
            }
        })
        .ok_or("the system's message bus didn't answer in 20 seconds")?;
    let os = conn.object_server();
    let e = |e: zbus::Error| e.to_string();
    os.at("/org/freedesktop/timedate1", timedate::Timedate).map_err(e)?;
    os.at("/org/freedesktop/locale1", locale::Locale).map_err(e)?;
    os.at("/org/freedesktop/hostname1", hostname::Hostname).map_err(e)?;
    let shared = power::Shared::default();
    os.at("/org/freedesktop/UPower/PowerProfiles", power::UPowerProfiles(shared.clone())).map_err(e)?;
    os.at("/net/hadess/PowerProfiles", power::HadessProfiles(shared.clone())).map_err(e)?;
    os.at("/org/freedesktop/RealtimeKit1", realtime::RealtimeKit::default()).map_err(e)?;
    os.at("/fun/hearth/System1", drives::HearthSystem).map_err(e)?;
    drives::serve(&conn).map_err(e)?;
    let mut any = false;
    for name in [
        "org.freedesktop.timedate1",
        "org.freedesktop.locale1",
        "org.freedesktop.hostname1",
        "org.freedesktop.UPower.PowerProfiles",
        "net.hadess.PowerProfiles",
        "org.freedesktop.RealtimeKit1",
        "org.freedesktop.UDisks2",
        "fun.hearth.System1",
    ] {
        // One refused (another program has it) doesn't stop the others.
        match conn.request_name(name) {
            Ok(_) => any = true,
            Err(x) => eprintln!("{name}: {x}"),
        }
    }
    if !any {
        return Err("the message bus gave none of the names (is its policy file there?)".into());
    }
    println!("ready");
    power::watch_holders(&conn, shared);
    // The bus going away ends the program; hearth-init starts it again.
    for n in 1u64.. {
        std::thread::sleep(std::time::Duration::from_secs(2));
        timedate::tick();
        drives::tick(&conn);
        if n % 15 == 0 {
            let alive = zbus::blocking::fdo::DBusProxy::new(&conn).and_then(|p| Ok(p.get_id()?));
            if alive.is_err() {
                return Err("the message bus went away".into());
            }
        }
    }
    Ok(())
}

/// Turning Wi-Fi and Bluetooth off and on (rfkill) is for the PC's administrators, without a password.
fn radios() -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let p = std::path::Path::new("/dev/rfkill");
    if !p.exists() {
        return Ok(());
    }
    let gid = auth::group_id("wheel").ok_or("there's no wheel group")?;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    if unsafe { libc::chown(c.as_ptr(), 0, gid) } != 0 || unsafe { libc::chmod(c.as_ptr(), 0o664) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}
