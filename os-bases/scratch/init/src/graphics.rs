//! Which graphics card the desktop draws on, and which of Mesa's drivers draws for it. hearth-init's start-up
//! check and hearth-desktop (the desktop on a normal start) both ask here, so they can't disagree.

use std::path::Path;
use std::process::Command;

/// The screen the PC's firmware set up before any graphics driver (always there on a UEFI PC), not a card's own.
pub fn firmware_screen(driver: &str) -> bool {
    matches!(driver, "simple-framebuffer" | "simpledrm" | "efi-framebuffer" | "vesa-framebuffer")
}

/// How the desktop draws on a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draw {
    /// MESA_LOADER_DRIVER_OVERRIDE, when Mesa wouldn't pick the right driver by itself.
    pub mesa: Option<&'static str>,
    /// For the log, in plain words.
    pub words: &'static str,
    /// On the processor, not the graphics card.
    pub software: bool,
}

/// On the processor: always works, slow. What everything falls back to.
pub fn software() -> Draw {
    Draw { mesa: Some("kms_swrast"), words: "in software, on the processor", software: true }
}

/// The driver for a card, by its kernel driver's name (/sys/class/drm/cardN/device/driver).
pub fn draw_with(driver: &str) -> Draw {
    match driver {
        // Intel has its own OpenGL driver in Mesa (iris), which Mesa picks by itself.
        "i915" | "xe" => Draw { mesa: None, words: "on the Intel graphics card (iris)", software: false },
        // AMD's OpenGL goes through Vulkan (zink on radv): Mesa's own AMD OpenGL driver needs LLVM, which Hearth
        // doesn't carry yet.
        "amdgpu" => Draw { mesa: Some("zink"), words: "on the AMD graphics card (radv, OpenGL through zink)", software: false },
        // Nvidia: NVK, OpenGL through zink.
        "nouveau" => Draw { mesa: Some("zink"), words: "on the Nvidia graphics card (NVK, OpenGL through zink)", software: false },
        // Nvidia's own driver, when its part was picked (games/nvidia-layer.sh): it brings its own OpenGL and Vulkan.
        "nvidia" => Draw { mesa: None, words: "on the Nvidia graphics card (Nvidia's own driver)", software: false },
        // A virtual machine's card without 3D, the firmware's screen, anything not known: software.
        _ => software(),
    }
}

/// The cards the kernel has, as (name, driver), in order: card0, card1... (not their plugs, card0-HDMI-A-1).
pub fn cards_in(sys: &Path) -> Vec<(String, String)> {
    let mut found: Vec<(u32, String, String)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(sys) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(n) = name.strip_prefix("card").and_then(|n| n.parse::<u32>().ok()) else { continue };
            let driver = std::fs::read_link(e.path().join("device/driver"))
                .ok()
                .and_then(|p| p.file_name().map(|d| d.to_string_lossy().into_owned()))
                .unwrap_or_default();
            found.push((n, name, driver));
        }
    }
    found.sort();
    found.into_iter().map(|(_, name, driver)| (name, driver)).collect()
}

/// The cards in this PC.
pub fn cards() -> Vec<(String, String)> {
    cards_in(Path::new("/sys/class/drm"))
}

/// The card the desktop goes on: the first with its own driver (a PC's card is often card1, after the firmware's
/// screen was card0), else the firmware's screen, else none.
pub fn pick(cards: &[(String, String)]) -> Option<&(String, String)> {
    cards.iter().find(|(_, d)| !d.is_empty() && !firmware_screen(d)).or_else(|| cards.first())
}

/// Firehold, as you (hearth, 1000), running `autostart` inside it, drawing the way `draw` says.
pub fn desktop(draw: &Draw, autostart: &str, runtime: &str) -> Command {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new("/bin/firehold-comp");
    c.args(["--tty-udev", "--no-xwayland", "--"])
        .args(["/bin/sh", "-c", autostart])
        .uid(1000)
        .gid(1000)
        .env("HOME", "/home/hearth")
        .env("USER", "hearth")
        .env("XDG_CURRENT_DESKTOP", "Hearth")
        // Mantel draws with tiny-skia (on the processor) for now: its picture goes to Firehold, which puts it on
        // the screen with the graphics card.
        .env("ICED_BACKEND", "tiny-skia")
        .env("RUST_LOG", "info")
        .env("XDG_RUNTIME_DIR", runtime)
        // the session's message bus (session_helpers), for apps that look for it
        .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={runtime}/bus"))
        .env("LIBSEAT_BACKEND", "seatd")
        .env("FIREHOLD_LOG", "info")
        // the Windows keys (Win+E, Alt+F4, Win+arrows...)
        .env("FIREHOLD_RC", "/usr/share/hearth/desktop/rc.xml")
        .env("PATH", "/bin")
        .env("NO_COLOR", "1");
    if let Some(m) = draw.mesa {
        c.env("MESA_LOADER_DRIVER_OVERRIDE", m);
    }
    c
}

/// Your session's own helpers, started as you before the desktop: the message bus other people's apps talk over
/// (D-Bus), sound (PipeWire) and what picks the speakers and headsets (WirePlumber). Each only when it's in the
/// system; a missing one is said, never fatal. Returns what was started, for the log.
pub fn session_helpers(runtime: &str) -> (Vec<std::process::Child>, Vec<String>) {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    let bus = format!("unix:path={runtime}/bus");
    let mut kids = Vec::new();
    let mut said = Vec::new();
    let list: [(&str, Vec<String>); 3] = [
        ("/bin/dbus-daemon", vec!["--session".into(), "--nofork".into(), "--nopidfile".into(), format!("--address={bus}")]),
        ("/bin/pipewire", vec![]),
        ("/bin/wireplumber", vec![]),
    ];
    for (program, args) in list {
        let name = program.trim_start_matches("/bin/");
        if !Path::new(program).exists() {
            said.push(format!("{name} isn't in this system: not started"));
            continue;
        }
        let log = std::fs::File::create(format!("/run/log/{name}.log")).ok();
        let mut c = Command::new(program);
        c.args(&args)
            .uid(1000)
            .gid(1000)
            .env("HOME", "/home/hearth")
            .env("USER", "hearth")
            .env("XDG_RUNTIME_DIR", runtime)
            .env("DBUS_SESSION_BUS_ADDRESS", &bus)
            .env("PATH", "/bin")
            .stdin(Stdio::null());
        match log.and_then(|f| f.try_clone().ok().map(|g| (f, g))) {
            Some((out, err)) => {
                c.stdout(Stdio::from(out)).stderr(Stdio::from(err));
            }
            None => {
                c.stdout(Stdio::null()).stderr(Stdio::null());
            }
        }
        match c.spawn() {
            Ok(k) => {
                said.push(format!("{name} started (its log: /run/log/{name}.log)"));
                kids.push(k);
                // the next one talks to this one
                std::thread::sleep(std::time::Duration::from_millis(400));
            }
            Err(e) => said.push(format!("couldn't start {name}: {e}")),
        }
    }
    (kids, said)
}

/// What the desktop needs before it starts: your runtime folder, and the cards' render nodes open to you (there's
/// no udev here to do it).
pub fn prepare(runtime: &str) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::create_dir_all(runtime);
    let _ = std::fs::set_permissions(runtime, std::fs::Permissions::from_mode(0o700));
    if let Ok(c) = std::ffi::CString::new(runtime) {
        unsafe {
            libc::chown(c.as_ptr(), 1000, 1000);
        }
    }
    // The sound card's devices too (PipeWire runs as you).
    if let Ok(rd) = std::fs::read_dir("/dev/snd") {
        for e in rd.flatten() {
            let _ = std::fs::set_permissions(e.path(), std::fs::Permissions::from_mode(0o666));
        }
    }
    if let Ok(rd) = std::fs::read_dir("/dev/dri") {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("renderD") {
                let _ = std::fs::set_permissions(e.path(), std::fs::Permissions::from_mode(0o666));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(name: &str, driver: &str) -> (String, String) {
        (name.to_string(), driver.to_string())
    }

    #[test]
    fn each_makers_card_gets_its_own_driver() {
        assert_eq!(draw_with("i915").mesa, None);
        assert_eq!(draw_with("xe").mesa, None);
        assert_eq!(draw_with("amdgpu").mesa, Some("zink"));
        assert_eq!(draw_with("nouveau").mesa, Some("zink"));
        for d in ["i915", "xe", "amdgpu", "nouveau"] {
            assert!(!draw_with(d).software, "{d} draws on the card");
        }
    }

    #[test]
    fn a_card_without_3d_or_not_known_draws_in_software() {
        for d in ["virtio_gpu", "bochs-drm", "simpledrm", "", "something-new"] {
            assert_eq!(draw_with(d), software(), "{d}");
        }
    }

    #[test]
    fn the_real_card_wins_over_the_firmwares_screen() {
        // a PC: the firmware's screen was card0, the graphics card came up as card1
        let cards = [c("card0", "simpledrm"), c("card1", "amdgpu")];
        assert_eq!(pick(&cards), Some(&c("card1", "amdgpu")));
        // a laptop with two: the first one with its own driver
        let cards = [c("card1", "i915"), c("card2", "nouveau")];
        assert_eq!(pick(&cards), Some(&c("card1", "i915")));
    }

    #[test]
    fn only_the_firmwares_screen_is_still_a_screen() {
        let cards = [c("card0", "simpledrm")];
        assert_eq!(pick(&cards), Some(&c("card0", "simpledrm")));
        assert!(firmware_screen("simpledrm") && firmware_screen("efi-framebuffer") && !firmware_screen("amdgpu"));
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn cards_are_read_in_order_without_their_plugs() {
        let dir = std::env::temp_dir().join(format!("hearth-cards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (card, driver) in [("card10", "nouveau"), ("card2", "amdgpu"), ("card2-HDMI-A-1", ""), ("renderD128", "")] {
            std::fs::create_dir_all(dir.join(card).join("device")).unwrap();
            if !driver.is_empty() {
                std::os::unix::fs::symlink(format!("../../../bus/pci/drivers/{driver}"), dir.join(card).join("device/driver")).unwrap();
            }
        }
        assert_eq!(cards_in(&dir), vec![c("card2", "amdgpu"), c("card10", "nouveau")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_override_is_only_set_when_mesa_needs_telling() {
        let has = |d: &Draw| desktop(d, "true", "/run/user/1000").get_envs().any(|(k, _)| k == "MESA_LOADER_DRIVER_OVERRIDE");
        assert!(!has(&draw_with("i915")));
        assert!(has(&draw_with("amdgpu")));
        assert!(has(&software()));
    }
}
