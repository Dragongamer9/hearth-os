//! Gaming › Fortnite and anti-cheat (the owner, Dec 2: "Fortnite on Linux is here, let's make it happen"; research in
//! hearth-workspace hearth/research/2026-12-02-fortnite-on-linux). Epic's Easy Anti-Cheat for Linux (v2) checks the PC
//! when a protected game starts: Secure Boot with well-known keys (Hearth boots Microsoft → Debian's signed shim, GRUB
//! and kernel), TPM 2.0 with measured boot, signed kernel and modules (Nvidia's too), lockdown in integrity mode, kexec
//! off, the BPF LSM, and IOMMU on without passthrough (not on handhelds). This page checks each one on this PC and says
//! what to do; "Get ready for Fortnite" adds the kernel options once (the admin password; a new boot entry, the one
//! before stays startable, a restart said before and after); "Undo" takes them out again; and the Epic Games Launcher
//! for Linux (Epic's own .deb) is got only when you press Get. Nothing here changes by itself.

use crate::cats::apps::kit::{self, *};
use crate::cats::apps::kit::button;
use crate::shared::Shared;
use crate::widgets::*;
use hearth_ui::ui::G;
use iced::Task;
use serde_json::{json, Value};

/// Hearth OS's module-signing key, the public half (os/system_files; the modules in the image are signed with it).
const KEY: &str = "/usr/share/hearth/keys/hearth-os-mok.der";

/// Epic's own download of the launcher for Debian and Ubuntu (Epic's site; it updates itself).
const EPIC_DEB: &str = "https://launcher-public-service-prod06.ol.epicgames.com/launcher/api/installer/download/EpicGamesLauncher-x86_64.deb";
/// The kernel options EAC v2 checks (lsm= is worked out from what this kernel runs, plus bpf).
const FIXED: &[&str] = &["lockdown=integrity", "module.sig_enforce=1", "sysctl.kernel.kexec_load_disabled=1"];
const IOMMU: &[&str] = &["iommu.passthrough=0", "intel_iommu=on"];

#[derive(Default)]
pub struct St {
    /// the one-time code the blue screen asks for, while the key waits to be approved
    pub code: String,
    pub c: Value,
    pub busy: Busy,
    pub say: Say,
    pub sure: bool,
}

#[derive(Debug, Clone)]
pub enum M {
    Again,
    GetEpic,
    Ev(Ev),
    Sure,
    Ready,
    Undo,
    Done(Res),
    OpenEpic,
    /// Part 2: approve Hearth OS's key (Nvidia's driver and acpi_call, signed with it in the image) at the next start
    Enroll,
    Enrolled(Res),
}

fn read_s(p: &str) -> String {
    std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn exists(p: &str) -> bool {
    std::path::Path::new(p).exists()
}

/// Is this a handheld (IOMMU isn't asked for there)?
fn handheld() -> bool {
    let n = format!("{} {}", read_s("/sys/class/dmi/id/product_name"), read_s("/sys/class/dmi/id/board_name")).to_lowercase();
    ["rog ally", "rc71", "rc72", "legion go", "83e1", "83l3", "83n6", "83n0", "jupiter", "galileo", "claw", "steam deck"].iter().any(|k| n.contains(k))
}

/// An Nvidia graphics card in this PC.
fn nvidia() -> bool {
    std::fs::read_dir("/sys/bus/pci/devices")
        .map(|d| d.flatten().any(|e| read_s(&format!("{}/vendor", e.path().display())) == "0x10de" && read_s(&format!("{}/class", e.path().display())).starts_with("0x03")))
        .unwrap_or(false)
}

/// Hearth's own signing key (part 2) enrolled, so Hearth-signed Nvidia and acpi_call modules load with Secure Boot on.
fn hearth_key() -> bool {
    std::process::Command::new("mokutil").arg("--list-enrolled").output().map(|o| String::from_utf8_lossy(&o.stdout).contains("Hearth OS")).unwrap_or(false)
}

/// The lsm= list: what this kernel runs now (without capability, which is always on) and bpf.
fn lsm_value() -> String {
    let mut l: Vec<String> = read_s("/sys/kernel/security/lsm").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s != "capability").collect();
    for want in ["landlock", "lockdown", "yama", "bpf"] {
        if !l.iter().any(|x| x == want) {
            l.push(want.into());
        }
    }
    l.join(",")
}

/// Every requirement on this PC, as the page shows it.
pub fn check() -> Value {
    let efi = exists("/sys/firmware/efi");
    let sb = std::fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c").map(|b| b.last() == Some(&1)).unwrap_or(false);
    let tpm = exists("/sys/class/tpm/tpm0") && read_s("/sys/class/tpm/tpm0/tpm_version_major") == "2";
    let iommu = std::fs::read_dir("/sys/class/iommu").map(|d| d.count() > 0).unwrap_or(false);
    let lockdown = read_s("/sys/kernel/security/lockdown");
    let lsm = read_s("/sys/kernel/security/lsm");
    let kexec = read_s("/proc/sys/kernel/kexec_load_disabled") == "1";
    let tainted: u64 = read_s("/proc/sys/kernel/tainted").parse().unwrap_or(0);
    let cmd = read_s("/proc/cmdline");
    let hh = handheld();
    let nv = nvidia();
    let key = hearth_key();
    let acpi = exists("/sys/module/acpi_call");
    let key_file = exists(KEY);
    let moks = std::process::Command::new("mokutil").arg("--list-enrolled").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    // every enrolled MOK must be one Epic knows (Hearth OS's once Epic lists it)
    let other: Vec<String> = moks.lines().filter_map(|l| l.trim().strip_prefix("Subject:")).filter_map(|s| s.split("CN=").nth(1)).map(|s| s.split(',').next().unwrap_or("").trim().to_string()).filter(|cn| !cn.contains("Hearth OS")).collect();
    let pending = std::process::Command::new("mokutil").arg("--list-new").output().map(|o| String::from_utf8_lossy(&o.stdout).contains("Hearth OS")).unwrap_or(false);
    let launcher = ["/usr/bin/epic-games-launcher", "/opt/epic-games-launcher", "/opt/Epic Games Launcher", "/usr/share/applications/epic-games-launcher.desktop", "/usr/share/applications/com.epicgames.launcher.desktop"].iter().any(|p| exists(p));
    let ready_args = FIXED.iter().all(|a| cmd.split_whitespace().any(|w| w == *a)) && cmd.contains("lsm=") && lsm.contains("bpf");
    json!({
        "efi": efi, "secureBoot": sb, "tpm": tpm, "iommu": iommu, "handheld": hh,
        "lockdown": lockdown.contains("[integrity]") || lockdown.contains("[confidentiality]"),
        "bpf": lsm.split(',').any(|x| x == "bpf"), "kexec": kexec,
        "unsigned": tainted & (1 << 13) != 0, "nvidia": nv, "hearthKey": key, "acpiCall": acpi,
        "readyArgs": ready_args, "launcher": launcher, "lsm": lsm_value(),
        "keyFile": key_file, "otherMoks": other, "keyPending": pending,
    })
}

/// What stops "Get ready" on this PC (a driver that wouldn't load with Secure Boot on), in words; empty: nothing.
fn blocker(c: &Value) -> String {
    if gb(c, "nvidia") && !gb(c, "hearthKey") {
        return "This PC's Nvidia driver isn't signed with a key Epic trusts yet: with these options (and Secure Boot) it wouldn't load and the screen would fall back to a basic driver. Hearth's own signing key fixes this in a coming Hearth OS update.".into();
    }
    String::new()
}

/// What stops working (but doesn't stop the PC) until Hearth's key is in: the Legion Go's power limits (acpi_call).
fn caveat(c: &Value) -> String {
    if gb(c, "acpiCall") && !gb(c, "hearthKey") {
        return "With Secure Boot on, this handheld's custom power limits (TDP) stop working until Hearth's own signing key is in (acpi_call isn't signed yet). Games, Fortnite included, still run at the handheld's own power modes.".into();
    }
    String::new()
}

/// The kernel options for this PC.
fn args(c: &Value) -> Vec<String> {
    let mut v: Vec<String> = FIXED.iter().map(|s| s.to_string()).collect();
    v.push(format!("lsm={}", gs(c, "lsm")));
    if !gb(c, "handheld") {
        v.extend(IOMMU.iter().map(|s| s.to_string()));
    }
    v
}

pub fn open(_sh: &mut Shared, st: &mut St) -> Task<M> {
    st.say.clear();
    st.sure = false;
    st.c = check();
    Task::none()
}

pub fn update(_sh: &mut Shared, st: &mut St, m: M) -> Task<M> {
    match m {
        M::Again => st.c = check(),
        M::GetEpic => {
            st.busy.start();
            // Epic's own .deb, over HTTPS from Epic, put in through hearth-admin (the admin password; kept across updates)
            let script = format!(
                "set -e; f=\"${{XDG_RUNTIME_DIR:-/tmp}}/EpicGamesLauncher-x86_64.deb\"; echo 'progress: 10 Downloading the Epic Games Launcher from Epic'; curl -fL --proto =https --retry 2 -o \"$f\" '{EPIC_DEB}'; echo 'progress: 70 Installing (your admin password)'; pkexec {} deb-install \"$f\"; rm -f \"$f\"",
                libexec("hearth-admin")
            );
            return job(vec!["sh".into(), "-c".into(), script], None, M::Ev);
        }
        M::Ev(e) => match e {
            Ev::Line(f, l) => st.busy.step(f, l),
            Ev::Done(r) => {
                st.busy.stop();
                st.c = check();
                if r.ok {
                    st.say.ok("The Epic Games Launcher is in. Sign in there, get Fortnite, and it sets up Easy Anti-Cheat the first time you play.");
                } else {
                    st.say.bad(if r.err.is_empty() { "It wasn't installed".into() } else { r.err });
                }
            }
        },
        M::Sure => st.sure = !st.sure,
        M::Ready => {
            st.sure = false;
            let b = blocker(&st.c);
            if !b.is_empty() {
                st.say.bad(b);
                return Task::none();
            }
            // a new boot entry with the options merged into the ones in use (ostree keeps the one before, startable)
            let mut cmd = vec!["pkexec".to_string(), "ostree".into(), "admin".into(), "instutil".into(), "set-kargs".into(), "--merge".into()];
            cmd.extend(args(&st.c).into_iter().map(|a| format!("--replace={a}")));
            return read(cmd, M::Done);
        }
        M::Undo => {
            st.sure = false;
            // the options in use now without Fortnite's (and without what ostree and the boot loader add themselves)
            let ours: Vec<String> = args(&st.c).iter().map(|a| a.split('=').next().unwrap_or("").to_string()).collect();
            let keep: Vec<String> = read_s("/proc/cmdline")
                .split_whitespace()
                .filter(|w| !w.starts_with("BOOT_IMAGE=") && !w.starts_with("ostree=") && !w.starts_with("initrd="))
                .filter(|w| !ours.iter().any(|o| w.split('=').next() == Some(o.as_str())))
                .map(|w| w.to_string())
                .collect();
            if !keep.iter().any(|w| w.starts_with("root=")) {
                st.say.bad("This PC's boot options couldn't be read, so nothing was changed.");
                return Task::none();
            }
            let mut cmd = vec!["pkexec".to_string(), "ostree".into(), "admin".into(), "instutil".into(), "set-kargs".into()];
            cmd.extend(keep);
            return read(cmd, M::Done);
        }
        M::Done(r) => {
            if r.ok {
                st.say.ok("Saved for the next start. Restart when you're ready: the start before stays in the boot menu if you need it.");
            } else {
                st.say.bad(if r.err.is_empty() { "Nothing was changed".into() } else { r.err });
            }
        }
        M::Enroll => {
            // a one-time code for the blue screen (MokManager) at the next start; never kept anywhere
            let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as u64 ^ d.as_secs()).unwrap_or(0) % 100_000_000;
            st.code = format!("{n:08}");
            let script = format!("printf '%s\\n%s\\n' '{c}' '{c}' | mokutil --import {KEY}", c = st.code);
            return read(vec!["pkexec".into(), "sh".into(), "-c".into(), script], M::Enrolled);
        }
        M::Enrolled(r) => {
            st.c = check();
            if !r.ok {
                st.code.clear();
                st.say.bad(if r.err.is_empty() { "The key wasn't put forward".into() } else { r.err });
            }
        }
        M::OpenEpic => {
            kit::open(&["gtk-launch", "epic-games-launcher"]);
            st.say.ok("Opening the Epic Games Launcher…");
        }
    }
    Task::none()
}

fn tick(ok: bool) -> &'static str {
    if ok {
        "✓"
    } else {
        "✗"
    }
}

pub fn view<'a>(sh: &'a Shared, st: &'a St) -> E<'a, M> {
    let p = sh.p;
    let c = &st.c;
    let mut v = crate::secs::SecVec::new();
    let hh = gb(c, "handheld");
    let need = [
        ("secureBoot", "Secure Boot", "On in this PC's firmware (BIOS) settings. Hearth starts with Debian's signed boot loader and kernel, which Epic trusts"),
        ("tpm", "TPM 2.0", "On in the firmware (fTPM on AMD, PTT on Intel)"),
        ("lockdown", "Kernel lockdown", "Integrity mode: Get ready below (Secure Boot turns it on too)"),
        ("bpf", "BPF security module", "Get ready below"),
        ("kexec", "kexec off", "Get ready below"),
        ("iommu", "IOMMU", if hh { "Not needed on a handheld" } else { "On in the firmware (AMD-Vi or VT-d); Get ready turns off passthrough" }),
    ];
    let all_ok = need.iter().all(|(k, _, _)| gb(c, k) || (*k == "iommu" && hh)) && !gb(c, "unsigned");
    v.push(head(&p, "Fortnite on Hearth OS"));
    v.push(
        r(G::Play, if all_ok { "This PC is ready for Fortnite" } else { "What Fortnite's anti-cheat needs" }, "Epic's Easy Anti-Cheat for Linux checks these when Fortnite starts. Missing one only shows an error in the game: it never bans you. Tournaments aren't supported on Linux yet.")
            .chip(if all_ok { "Ready" } else { "Not yet" }, if all_ok { Chip::Ok } else { Chip::Warn })
            .view(&p),
    );
    for (k, title, sub) in need {
        let ok = gb(c, k) || (k == "iommu" && hh);
        v.push(r(G::Shield, format!("{}  {title}", tick(ok)), sub).indent().view(&p));
    }
    let unsigned = gb(c, "unsigned");
    v.push(r(G::Shield, format!("{}  Signed drivers only", tick(!unsigned)), if unsigned { "A driver that isn't signed is loaded now" } else { "Every driver loaded is signed" }).indent().view(&p));
    let cv = caveat(c);
    if !cv.is_empty() {
        v.push(r(G::Info, "Power limits", cv).chip("Note", Chip::Warn).view(&p));
    }
    let b = blocker(c);
    if !b.is_empty() {
        v.push(r(G::Info, "Not on this PC yet", b.clone()).chip("Waiting", Chip::Warn).view(&p));
    }
    // Part 2: Hearth OS's own key for the drivers Hearth builds (Nvidia's, acpi_call)
    if (gb(c, "nvidia") || gb(c, "acpiCall")) && !gb(c, "hearthKey") {
        v.push(head(&p, "Hearth's signing key"));
        if !gb(c, "keyFile") {
            v.push(r(G::Info, "Coming in a Hearth OS update", "Hearth OS's own key signs this PC's Nvidia driver (or the Legion Go's power driver) in a coming update. Then you approve it here once.").view(&p));
        } else if !st.code.is_empty() || gb(c, "keyPending") {
            let code = if st.code.is_empty() { "the code you were shown".to_string() } else { st.code.clone() };
            v.push(r(G::Shield, "Approve it at the next start", format!("Restart. A blue screen (Shim UEFI key management) comes up: press a key, pick Enroll MOK, Continue, Yes, type {code}, then Reboot. Keep Secure Boot off until it's done.")).chip("Waiting", Chip::Warn).view(&p));
        } else {
            v.push(r(G::Shield, "Approve Hearth OS's key", "This PC's drivers that Hearth builds are signed with Hearth OS's own key. Approve it once (your admin password, then a blue screen at the next start) and they load with Secure Boot on").on(M::Enroll).view(&p));
        }
    }
    if let Some(o) = c.get("otherMoks").and_then(|x| x.as_array()).filter(|a| !a.is_empty()) {
        let names: Vec<String> = o.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        v.push(r(G::Info, "A key Epic doesn't know is approved on this PC", format!("{}: Easy Anti-Cheat needs every approved key to be one it knows. Remove it with mokutil --delete if you don't need it.", names.join(", "))).chip("Check", Chip::Warn).view(&p));
    }
    v.push(head(&p, "Get ready"));
    if gb(c, "readyArgs") {
        v.push(r(G::Update, "Hearth's part is done", "The kernel options are set. What's left is in the firmware: the ✗ items above.").chip("Set", Chip::Ok).view(&p));
        v.push(r(G::Update, "Undo", "Take the Fortnite options out again (a restart; the start before stays in the boot menu)").on(M::Undo).view(&p));
    } else if b.is_empty() {
        v.push(r(G::Update, "Get ready for Fortnite", "Adds the kernel options Easy Anti-Cheat checks (lockdown, signed drivers only, kexec off, the BPF security module, IOMMU without passthrough). Your admin password, once. It needs a restart, and the start before stays in the boot menu").on(M::Sure).view(&p));
        if st.sure {
            v.push(buttons(vec![button(&p, "Yes, add them (restart after)", true, Some(M::Ready)), button(&p, "Cancel", false, Some(M::Sure))]));
        }
    }
    v.push(head(&p, "The Epic Games Launcher"));
    if gb(c, "launcher") {
        v.push(r(G::Grid, "Epic Games Launcher", "Installed (Epic's own app; it updates itself). Fortnite installs Easy Anti-Cheat the first time it starts").chev().on(M::OpenEpic).view(&p));
    } else {
        v.push(r(G::Update, "Get the Epic Games Launcher", "Epic's own launcher for Linux (Debian 12 or newer), from Epic. Your admin password once").on(M::GetEpic).view(&p));
    }
    opt(&mut v, busy_view(&p, &st.busy, "Getting the Epic Games Launcher…"));
    v.push(r(G::Update, "Check again", "After changing something in the firmware or restarting").on(M::Again).view(&p));
    opt(&mut v, say_view(&p, &st.say));
    v.push(small(&p, "Fortnite then shows in Hearth Games, and in Steam Game Mode through Hearth Sync. Steam Deck and other SteamOS devices can't run it yet."));
    page(v)
}
