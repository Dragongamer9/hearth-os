//! Settings › System › Send logs: everything useful for a bug report in one text file, with personal details
//! taken out, saved in the home folder and on any USB drive or SD card that's plugged in, and (Send) sent to
//! Hearth OS's own bug-report service (the player counter's server), which answers with a short code: the
//! person shares the code or link with the developer, who reads the logs with it. Kept there 14 days.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;


fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let skip = lines.len().saturating_sub(n);
    let mut out = String::new();
    if skip > 0 { out.push_str(&format!("[… {skip} older lines left out …]\n")); }
    out.push_str(&lines[skip..].join("\n"));
    out
}

/// The newest `max` bytes of a section (whole lines).
fn cap(text: &str, max: usize) -> String {
    if text.len() <= max { return text.to_string(); }
    let mut from = text.len() - max;
    while !text.is_char_boundary(from) { from += 1; }
    let from = text[from..].find('\n').map(|i| from + i + 1).unwrap_or(from);
    format!("[… {} KB of older lines left out …]\n{}", from / 1024, &text[from..])
}

/// The journal without crash dumps' module lists and stack traces (thousands of lines each, which pushed Hearth's
/// own log out of a report): each crash keeps its "Process … dumped core" line and the first frames of its first
/// thread.
pub fn without_dump_details(journal: &str) -> String {
    let mut out = Vec::new();
    let mut frames = 0usize;
    let mut in_dump = false;
    let mut hidden = 0usize;
    for l in journal.lines() {
        let t = l.trim_start();
        let continuation = l.starts_with(' ') || l.starts_with('\t');
        if !continuation { in_dump = l.contains("dumped core"); frames = 0; if hidden > 0 { out.push(format!("    [… {hidden} lines of the crash dump left out …]")); hidden = 0; } out.push(l.to_string()); continue; }
        if in_dump {
            if t.starts_with('#') && frames < 6 { frames += 1; out.push(l.to_string()); continue; }
            if t.starts_with("Stack trace of thread") && frames == 0 { out.push(l.to_string()); continue; }
            if !t.is_empty() { hidden += 1; }
            continue;
        }
        out.push(l.to_string());
    }
    if hidden > 0 { out.push(format!("    [… {hidden} lines of the crash dump left out …]")); }
    out.join("\n")
}

/// The older desktops' logs in ~/.local/share/nimbus: 1.13's KDE Plasma and GNOME (retired in 1.14) and an earlier
/// Hearth's Plasma / COSMIC. Nothing writes them any more; a report still shows old ones when they're there.
const DESKTOP_LOGS: [(&str, &str); 5] = [("kde.log", "KDE Plasma (1.13, retired)"), ("gnome.log", "GNOME (1.13, retired)"), ("plasma.log", "Hearth Plasma (before 1.13)"),
                                         ("cosmic.log", "Hearth COSMIC"), ("cosmic-companion.log", "Hearth COSMIC companion")];

/// Steam Game Mode (Decky plugin): whether Decky and its service are installed and running, Hearth Sync's state
/// (docs/HEARTH-SYNC.md) and whether the older Hearth plugin is still there, and the newest lines of the plugin's log (Decky writes each plugin's log to ~/homebrew/logs/<plugin>/, one
/// file per start; the plugin logs picture failures by reason and count, never paths) and the parts that turned
/// themselves off (~/homebrew/settings/<plugin>/errors.log). `services` is what systemctl says about the services.
pub fn decky_report(root: &Path, home: &Path, services: &str) -> String {
    let st = crate::steam_mode::decky_status(root, home);
    let mut out = format!("Decky installed: {} (via {}), Hearth Sync: {}, shipped with Hearth: {}, old Hearth plugin still present: {}, Steam remote debugging: {}\n{}\n",
        st["installed"], st["via"].as_str().unwrap_or("none"), st["plugin"], st["shipped"], st["oldPlugin"], st["cefDebugging"], services.trim_end());
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in ["homebrew/logs/Hearth Sync", "homebrew/logs/decky-hearth-sync", "homebrew/logs/Hearth", "homebrew/logs/decky-hearth"] {
        for e in std::fs::read_dir(home.join(dir)).into_iter().flatten().flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "log").unwrap_or(false) {
                let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                if newest.as_ref().map(|(n, _)| t > *n).unwrap_or(true) { newest = Some((t, p)); }
            }
        }
    }
    match newest.and_then(|(_, p)| std::fs::read_to_string(&p).ok().map(|t| (p, t))) {
        Some((p, t)) => out.push_str(&format!("\n--- {} log ({}):\n{}\n", if p.to_string_lossy().contains("ync/") { "Hearth Sync" } else { "Old Hearth plugin" },
            p.file_name().unwrap_or_default().to_string_lossy(), tail(&t, 300))),
        None => out.push_str("\n--- Hearth Sync log: none found (the plugin hasn't run in Steam Game Mode yet)\n"),
    }
    for dir in ["homebrew/settings/Hearth", "homebrew/settings/decky-hearth"] {   // the old plugin's parts (Hearth Sync has none)
        if let Ok(t) = std::fs::read_to_string(home.join(dir).join("errors.log")) {
            if !t.trim().is_empty() { out.push_str(&format!("\n--- Parts that turned themselves off:\n{}\n", tail(&t, 50))); }
        }
    }
    out
}

fn sh(cmd: &str) -> String {
    crate::system::run_timeout("sh", &["-c", &format!("{cmd} 2>&1")], Duration::from_secs(15)).unwrap_or_else(|e| format!("({e})"))
}

/// Each Hearth Store part on this PC and the version it runs (part.json), else "built-in".
const STORE_PARTS_SH: &str = r##"
d="${HEARTH_PARTS:-$HOME/.local/share/hearth/parts}"
[ -d "$d" ] || { echo "No Store updates installed: every part runs its built-in copy"; exit 0; }
for f in "$d"/*/part.json; do
  [ -f "$f" ] || continue
  python3 -c 'import json,sys; j=json.load(open(sys.argv[1])); print("%-32s %s (for Hearth OS %s)" % (j.get("id","?"), j.get("version","?"), j.get("os","?")))' "$f" 2>/dev/null || echo "$f: can't be read"
done
"##;

/// Hearth Link's status (each PC it knows, reachable or not, and why), the Hearth network (on, running, its setup and
/// each of your devices: connected, direct or relay; names only, no addresses), Tailscale's peers while it's there
/// (names only, no addresses), and Hearth Link's and PC Remote Play's lines in this start's journal.
pub const LINK_SH: &str = r##"
if command -v hearth-link >/dev/null 2>&1; then timeout 6 hearth-link status | head -c 20000; else echo "Hearth Link isn't installed"; fi
echo; echo "--- The Hearth network"
if command -v hearth-link >/dev/null 2>&1; then
  timeout 6 hearth-link call net.status 2>/dev/null | python3 -c '
import json, sys
try:
    v = json.loads(sys.stdin.read().strip().splitlines()[-1])
except Exception:
    print("Hearth Link did not answer about the Hearth network"); sys.exit(0)
print("on: %s, running: %s, setup: %s, names: %s, clash: %s" % (v.get("on"), v.get("running"), v.get("setup"), v.get("names"), v.get("clash")))
for p in v.get("peers") or []:
    print("  %s: %s%s" % (p.get("host") or p.get("name"), "connected" if p.get("connected") else "not connected",
                          "" if p.get("relay") is None else (" (relay)" if p.get("relay") else " (direct)")))
' 2>/dev/null || echo "Hearth Link did not answer about the Hearth network"
else echo "Hearth Link isn't installed"; fi
echo; echo "--- Tailscale (while it's there)"
if command -v tailscale >/dev/null 2>&1; then timeout 4 tailscale status 2>&1 | awk '{ $1=""; print }' | head -40; else echo "Tailscale isn't installed"; fi
echo; echo "--- Hearth Link and PC Remote Play (this start)"
journalctl --user -b --no-pager -n 150 -t hearth-link -t hearth-pc-remote-play 2>/dev/null | tail -n 150
"##;

/// The screen: gamescope's whole mode list (and the fastest rate at each size), the mode Hearth asked gamescope
/// for, and per kernel connector its status, modes and decoded EDID (the TV's own list: its fastest link, HDMI 2.1
/// FRL rate, 4K rates, VRR range). Serial numbers are left out.
const SCREEN_SH: &str = r##"
echo "--- gamescope: every mode of the external screen"
list=$(xprop -root GAMESCOPE_DISPLAY_MODE_LIST_EXTERNAL 2>/dev/null | sed -n 's/^[^"]*"\(.*\)".*/\1/p')
if [ -n "$list" ]; then
  echo "$list"
  echo "($(echo "$list" | wc -w) modes) fastest at each size: $(echo "$list" | tr ' ' '\n' | awk -F@ 'NF==2 { if (!($1 in m) || $2+0 > m[$1]+0) { if (!($1 in m)) o[++n]=$1; m[$1]=$2 } } END { for (i=1;i<=n;i++) printf "%s@%s ", o[i], m[o[i]] }')"
else
  echo "(none: not in Game Mode, or the built-in screen)"
fi
xprop -root GAMESCOPE_DISPLAY_EDID_PATH GAMESCOPE_DISPLAY_REFRESH_RATE_FEEDBACK 2>/dev/null
pid=$(xprop -root GAMESCOPE_PID 2>/dev/null | awk '{print $3}')
[ -n "$pid" ] && [ -r "/proc/$pid/cmdline" ] && echo "gamescope started as: $(tr '\0' ' ' < /proc/$pid/cmdline)"
echo "gamescope version: $(rpm -q gamescope 2>/dev/null || gamescope --version 2>&1 | head -1)"
conf="${XDG_CONFIG_HOME:-$HOME/.config}/nimbus"
grep -hE '^[[:space:]]*(export[[:space:]]+)?NIMBUS_GAMESCOPE_ARGS=' "$conf/session.conf" 2>/dev/null || echo "session.conf: no gamescope options (gamescope starts at the screen's own mode)"
[ -f "$conf/display-pending.json" ] && echo "a new mode is waiting to be kept: $(cat "$conf/display-pending.json")"
[ -n "$GAMESCOPE_MODE_SAVE_FILE" ] && echo "GAMESCOPE_MODE_SAVE_FILE=$GAMESCOPE_MODE_SAVE_FILE"
echo "--- the kernel's modes with their refresh rates (hearth-screen; * = the screen's preferred mode)"
python3 /usr/libexec/nimbus/hearth-screen list 2>&1 | head -20
s="${XDG_CONFIG_HOME:-$HOME/.config}/gamescope/scripts/hearth-builtin-panel.lua"
[ -f "$s" ] && echo "built-in screen script for gamescope: $(sed -n 1,2p "$s" | tr '\n' ' ')"
[ -f "$conf/display-reverted.json" ] && echo "a mode the session couldn't use (Game Mode offers Try again): $(cat "$conf/display-reverted.json")"
echo "--- gamescope's own messages about the screen (this boot)"
{ journalctl -b --no-pager -o cat 2>/dev/null; tail -n 400 "${XDG_DATA_HOME:-$HOME/.local/share}/nimbus/gamescope.log" 2>/dev/null; } | grep -aE '^\[gamescope\].*(drm|DRM|mode|connector|flip|commit|abort|Error|backend)|^gamescope: .*Assertion' | grep -av 'appid clash' | tail -40
for c in /sys/class/drm/card*-*; do
  [ -r "$c/status" ] || continue
  st=$(cat "$c/status")
  echo; echo "--- ${c##*/}: $st, $(cat "$c/enabled" 2>/dev/null), $(cat "$c/dpms" 2>/dev/null)"
  [ "$st" = connected ] || continue
  echo "kernel's modes (sizes only): $(paste -sd' ' "$c/modes" 2>/dev/null)"
  # sysfs gives edid a size of 0 (known only once read): read a byte, never test the size (-s was always "no EDID").
  [ -n "$(head -c 1 "$c/edid" 2>/dev/null | od -An -tx1)" ] || { echo "(no EDID)"; continue; }
  d=""
  if command -v edid-decode >/dev/null 2>&1; then d=$(edid-decode "$c/edid" 2>&1)
  elif command -v di-edid-decode >/dev/null 2>&1; then d=$(di-edid-decode "$c/edid" 2>&1)
  fi
  if [ -n "$d" ]; then
    d=$(echo "$d" | grep -viE 'serial')
    echo "EDID summary ($(wc -c < "$c/edid") bytes):"
    echo "$d" | grep -iE 'Display Product Name|Manufacturer:|Model:|Made in|Monitor ranges|Display Range Limits|TMDS|Fixed Rate Link|FRL|DSC|VRR|ALLM|QMS|Max.*Pixel Clock|HDMI Forum|Vendor-Specific Data Block \(HDMI|Colorimetry|HDR Static|3840x2160|4096x2160|2560x1440|1920x1080 .*(1[0-9][0-9])\.' | sed 's/^[[:space:]]*/  /' | head -80
    echo "EDID in full:"
    echo "$d" | sed 's/^/  /' | head -500
  else
    echo "EDID ($(wc -c < "$c/edid") bytes; edid-decode isn't installed):"
    od -An -tx1 -v "$c/edid" | head -48
  fi
done
true
"##;

/// The graphics driver the screen link was made with: Nvidia's version, open or closed kernel modules, its display
/// options (hdmi_deepcolor, disable_hdmi_frl...), modprobe.d, the kernel command line, and the kernel's messages
/// about HDMI links (FRL link training) this boot.
const DRIVER_SH: &str = r##"
if [ -e /proc/driver/nvidia/version ]; then
  head -2 /proc/driver/nvidia/version
  command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi --query-gpu=name,driver_version,vbios_version --format=csv,noheader
  echo "nvidia module: version $(modinfo -F version nvidia 2>/dev/null), license $(modinfo -F license nvidia 2>/dev/null) (Dual MIT/GPL = the open kernel modules)"
  for m in nvidia_modeset nvidia_drm; do
    [ -d "/sys/module/$m/parameters" ] && echo "$m: $(cd "/sys/module/$m/parameters" && grep -s . * | tr '\n' ' ')"
  done
  grep -sE 'EnableGpuFirmware|PreserveVideoMemory|TemporaryFilePath|EnableMSI|DynamicPowerManagement:' /proc/driver/nvidia/params | tr '\n' ' '; echo
else
  for d in /sys/class/drm/card[0-9]; do [ -e "$d/device/driver" ] && echo "${d##*/}: $(basename "$(readlink "$d/device/driver")")"; done
fi
echo "modprobe.d: $(grep -rhsE '^[[:space:]]*(options|blacklist|install)[[:space:]].*(nvidia|nouveau|nova|amdgpu|i915|xe)' /usr/lib/modprobe.d /etc/modprobe.d /run/modprobe.d | tr '\n' ';')"
echo "kernel command line: $(cat /proc/cmdline)"
echo "kernel: $(uname -r)"
echo "--- kernel messages about screens and HDMI links (this boot)"
journalctl -k -b --no-pager 2>/dev/null | grep -iE 'frl|hdmi|nvidia-modeset|nvkms|NVRM|link training|edid|drm.*(connector|mode)' | tail -60
# 1.14 (the owner's i3-N305 laptop froze: "Atomic commit failed: Device or resource busy", an i915_flip worker in D):
# Screen power saving (PSR) as Hearth set it, the driver's own PSR switch, the kernel's words about flips, PSR and
# stuck tasks, and how much the memory stalled (a flip can wait on memory being brought back from swap).
echo "--- screen power saving (PSR, hearth-screen-psr; Settings > Display)"
[ -x /usr/libexec/nimbus/hearth-screen-psr ] && python3 /usr/libexec/nimbus/hearth-screen-psr status 2>&1 | head -c 4000; echo
[ -r /sys/module/i915/parameters/enable_psr ] && echo "i915 enable_psr (start option): $(cat /sys/module/i915/parameters/enable_psr)"
echo "--- kernel messages about flips, PSR and stuck tasks (this boot)"
journalctl -k -b --no-pager 2>/dev/null | grep -iE 'psr|flip_done|atomic update|vblank wait|hung_task|blocked for more than|i915.*(error|timed out|hang)' | tail -40
echo "--- memory stalls (PSI) and zram"
echo "memory: $(tr '\n' ' ' < /proc/pressure/memory 2>/dev/null) | cpu: $(tr '\n' ' ' < /proc/pressure/cpu 2>/dev/null)"
for z in /sys/block/zram*; do [ -d "$z" ] && echo "${z##*/}: algorithm $(cat "$z/comp_algorithm" 2>/dev/null) | size $(cat "$z/disksize" 2>/dev/null) | mm_stat $(cat "$z/mm_stat" 2>/dev/null)"; done
tail -n 5 /var/lib/hearth/memory/guard.log 2>/dev/null
true
"##;

/// The sound chips, their drivers and the touchscreens, and whether this account can read the system's log at all. An HP
/// Chromebook's log (Dec 24, 2026) had no speakers and a dead touchscreen, and nothing said which chips it has; its
/// kernel messages were all "No entries", which was the account not being allowed to read them. ($SYS: tests.)
const HARDWARE_SH: &str = r##"
SYS=${SYS:-/sys}
echo "maker: $(cat "$SYS/class/dmi/id/sys_vendor" 2>/dev/null) | model: $(cat "$SYS/class/dmi/id/product_name" 2>/dev/null) | family: $(cat "$SYS/class/dmi/id/product_family" 2>/dev/null) | firmware: $(cat "$SYS/class/dmi/id/bios_vendor" "$SYS/class/dmi/id/bios_version" 2>/dev/null | tr '\n' ' ')"
echo "board: $(cat "$SYS/class/dmi/id/board_vendor" 2>/dev/null) $(cat "$SYS/class/dmi/id/board_name" 2>/dev/null)"
echo "--- USB devices (maker:kind, what it says it is)"
for d in "$SYS"/bus/usb/devices/*; do [ -f "$d/idVendor" ] && echo "${d##*/}: $(cat "$d/idVendor"):$(cat "$d/idProduct") $(cat "$d/manufacturer" 2>/dev/null) $(cat "$d/product" 2>/dev/null)"; done
echo "--- lights the kernel has"; ls "$SYS/class/leds" 2>/dev/null | grep -vE 'input[0-9]+::|phy|mmc' | tr '\n' ' '; echo
echo "--- sound cards"; cat /proc/asound/cards 2>/dev/null || echo "none"
for d in "$SYS"/bus/pci/devices/*; do
  case "$(cat "$d/class" 2>/dev/null)" in 0x0401*|0x0403*|0x0480*) echo "sound chip ${d##*/}: $(cat "$d/vendor"):$(cat "$d/device"), driver $(basename "$(readlink "$d/driver" 2>/dev/null)")";; esac
done
for i in DLGS7219 10EC5682 RTL5682 10134242 MX98357A MX98360A RTL1015 RTL1019 NAU88 ESSX83 CSC35 TIAS; do
  for d in "$SYS"/bus/acpi/devices/$i*; do [ -e "$d" ] && echo "amplifier or headphone chip: ${d##*/} (status $(cat "$d/status" 2>/dev/null))"; done
done
grep -hsE 'snd|sof' /etc/modprobe.d/*.conf | sed 's/^/option: /'
echo "--- touchscreens and touchpads (I2C)"
for d in "$SYS"/bus/i2c/devices/i2c-*:*; do [ -e "$d" ] && echo "${d##*/}: driver $([ -e "$d/driver" ] && basename "$(readlink -f "$d/driver")" || echo 'none: nothing runs it')"; done
echo "--- the kernel's words about them (this boot)"
k=$(journalctl -k -b --no-pager -o short 2>/dev/null | grep -v '^-- ')
if [ -n "$k" ]; then echo "$k" | grep -iE 'snd|sof-|sound|hdaudio|i2c_hid|elants|raydium|goodix|touch' | tail -60
else echo "this account can't read the system's log, so the kernel's messages above and below are missing (groups: $(id -Gn); the log's folder: $(ls -ldn /var/log/journal/*/ 2>&1 | head -3 | tr '\n' ';'); systemd-journal is group $(getent group systemd-journal | cut -d: -f3))"; fi
true
"##;

/// Sleep: whether the device really sleeps (and reaches the processor's deepest state, s0i3 on AMD, where the fans
/// stop and the battery barely drops) or only turns the screen off; who handles the power button (logind, Hearth,
/// Handheld Daemon's powerbuttond, Steam's); who holds sleep off; what can wake it and what did; the last sleeps
/// with how long they lasted; and how the previous boot ended (asleep, or stuck waking up).
const SLEEP_SH: &str = r##"
echo "sleep states: $(cat /sys/power/state 2>/dev/null) | mem_sleep: $(cat /sys/power/mem_sleep 2>/dev/null) | disk: $(cat /sys/power/disk 2>/dev/null)"
printf 'suspend counters: '
for f in success fail failed_freeze failed_prepare failed_suspend failed_suspend_late failed_suspend_noirq failed_resume last_failed_dev last_failed_errno last_failed_step last_hw_sleep total_hw_sleep max_hw_sleep; do
  [ -r "/sys/power/suspend_stats/$f" ] && printf '%s=%s ' "$f" "$(cat "/sys/power/suspend_stats/$f" 2>/dev/null)"
done
echo
echo "(hw_sleep: microseconds in the deepest sleep, s0i3; a sleep that leaves total_hw_sleep unchanged never got there: the fans keep running and the battery drains)"
echo "last wake IRQ: $(cat /sys/power/pm_wakeup_irq 2>/dev/null || echo none)"
printf 'modules: '; for m in amd_pmc amdgpu asus_wmi asus_nb_wmi asus_armoury hid_asus hid_asus_ally; do [ -d "/sys/module/$m" ] && printf '%s ' "$m"; done; echo
for f in /sys/devices/platform/asus-nb-wmi/mcu_powersave /sys/class/firmware-attributes/asus-armoury/attributes/mcu_powersave/current_value; do
  [ -r "$f" ] && echo "ASUS MCU powersave ($f): $(cat "$f" 2>/dev/null)"
done
cat /sys/kernel/debug/amd_pmc/s0ix_stats 2>/dev/null || echo "amd_pmc s0ix_stats: needs root (total_hw_sleep above is the same time)"
echo "--- who handles the power button"
for p in HandlePowerKey HandlePowerKeyLongPress HandleSuspendKey HandleLidSwitch HandleLidSwitchExternalPower HandleLidSwitchDocked IdleAction; do
  printf '%s=%s ' "$p" "$(busctl get-property org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager "$p" 2>/dev/null | cut -d' ' -f2-)"
done
echo
grep -rsE '^[[:space:]]*(Handle|Idle|Inhibit|Suspend|Allow|HibernateDelay|MemorySleepMode)' /etc/systemd/logind.conf /etc/systemd/logind.conf.d /usr/lib/systemd/logind.conf.d /run/systemd/logind.conf.d /etc/systemd/sleep.conf /etc/systemd/sleep.conf.d /usr/lib/systemd/sleep.conf.d /run/systemd/sleep.conf.d
echo "power button helpers running: $(pgrep -af 'hearth-buttons|steamos-powerbuttond|powerbuttond' | grep -v pgrep | sed 's/^[0-9]* //' | paste -sd';' -)"
gp='not running'
for p in $(pgrep -x steam 2>/dev/null); do tr '\0' ' ' <"/proc/$p/cmdline" 2>/dev/null | grep -q -- '-gamepadui' && gp=running; done
echo "Steam's gamepad UI (Handheld Daemon's powerbuttond only acts while it runs): $gp"
journalctl -b --no-pager -u hhd 2>/dev/null | grep -iE 'PBTN|powerbutton|power button|inhibit|Executing (short|long) press|systemctl suspend' | tail -12
echo "when it last woke up (Hearth's sleep hook, /run/hearth-resumed, seconds of uptime): $(cat /run/hearth-resumed 2>/dev/null || echo 'not this boot') | uptime now: $(cut -d' ' -f1 /proc/uptime 2>/dev/null)"
echo "--- inhibitors (block = sleep refused while held; delay = held off a few seconds)"
systemd-inhibit --list --no-pager 2>&1
echo "--- what can wake the device"
awk 'NR>1 && $3 ~ /enabled/ {printf "%s(%s) ", $1, $4} END {print ""}' /proc/acpi/wakeup 2>/dev/null | sed 's/^/ACPI: /'
for d in /sys/bus/usb/devices/*; do
  [ "$(cat "$d/power/wakeup" 2>/dev/null)" = enabled ] && [ -r "$d/idVendor" ] && echo "USB ${d##*/}: $(cat "$d/idVendor"):$(cat "$d/idProduct") $(cat "$d/product" 2>/dev/null)"
done
for d in /sys/bus/serio/devices/*; do [ -r "$d/power/wakeup" ] && echo "serio ${d##*/} ($(cat "$d/description" 2>/dev/null)): wakeup $(cat "$d/power/wakeup")"; done
echo "wake sources that fired (count, name, device):"
for w in /sys/class/wakeup/wakeup*; do
  [ -r "$w/event_count" ] && echo "$(cat "$w/event_count") $(cat "$w/name") $(readlink -f "$w/device" 2>/dev/null | sed 's|^/sys/devices/||')"
done | sort -rn | awk '$1 > 0' | head -12
echo "--- fans and battery now"
for h in /sys/class/hwmon/hwmon*; do for f in "$h"/fan*_input; do [ -r "$f" ] && echo "$(cat "$h/name") ${f##*/}: $(cat "$f") RPM"; done; done
for b in /sys/class/power_supply/*; do
  [ "$(cat "$b/type" 2>/dev/null)" = Battery ] && echo "${b##*/}: $(cat "$b/capacity" 2>/dev/null)% $(cat "$b/status" 2>/dev/null), power_now=$(cat "$b/power_now" 2>/dev/null) energy_now=$(cat "$b/energy_now" 2>/dev/null)"
done
echo "--- sleeps this boot: when, and how long"
journalctl -b -k -o short-unix --no-pager 2>/dev/null | grep -E 'PM: suspend (entry|exit)' | while read -r t rest; do
  case "$rest" in
    *entry*) s=${t%.*}; echo "$(date -d "@$s" '+%F %T') went to sleep (${rest##*entry })";;
    *exit*) [ -n "$s" ] && echo "$(date -d "@${t%.*}" '+%F %T') woke up after $(( ${t%.*} - s )) s"; s="";;
  esac
done
echo "--- who asked for each sleep, power presses ignored after waking, kernel and logind around sleep (this boot, oldest first)"
echo "(hearth-sleep: Hearth Game Mode, Desktop Mode, hearth-buttons and Hearth's sleep hook; hhd: Handheld Daemon's powerbuttond)"
# One journalctl each: -k with -u matched only kernel lines from those units (none), so this part came out empty.
{
  journalctl -b --no-pager -o short-iso-precise -k 2>/dev/null | grep -iE 'PM: |s2idle|ACPI: PM|Low-level resume|amd_pmc|deepest|suspend|wakeup|freez|restarting tasks|hardware sleep|resume'
  journalctl -b --no-pager -o short-iso-precise -u systemd-logind -u systemd-suspend.service -u systemd-suspend-then-hibernate.service -u systemd-hibernate.service 2>/dev/null | grep -iE 'power key|suspend|sleep|lid|hibernat|wake|resume|inhibit'
  journalctl -b --no-pager -o short-iso-precise -t hearth-sleep 2>/dev/null
  journalctl -b --no-pager -o short-iso-precise -u hhd 2>/dev/null | grep -E 'Executing (short|long) press|systemctl suspend|woke up from sleep'
} | grep -v '^-- ' | sort -s -k1,1 | tail -100
echo "--- how the previous boot ended (asleep and never woke, or stuck waking up?)"
journalctl --list-boots --no-pager 2>/dev/null | tail -5
journalctl -b -1 -k --no-pager -o short-precise 2>/dev/null | grep -iE 'PM: |s2idle|ACPI: PM|amd_pmc|amdgpu|deepest|wakeup|resume' | tail -20
echo "(its last kernel lines)"
journalctl -b -1 -k --no-pager -o short-precise 2>/dev/null | tail -12
journalctl -b -1 --no-pager -o short-precise -u systemd-logind -u systemd-suspend.service 2>/dev/null | tail -10
true
"##;

/// Personal details out: the home folder's path (as ~), sign-in tokens, e-mail addresses, Steam account ids, Wi-Fi
/// passwords. The user name stays (the owner, Dec 10, 2026: "needs to show username now", after he couldn't find his
/// dad's username to sign in at the console), and it's also in "About this device".
pub fn redact(text: &str, user: &str, home: &str) -> String {
    let mut t = text.to_string();
    if home.len() > 1 { t = t.replace(home, "~"); }
    // The same home folder by its other name (/home/me and /var/home/me are one folder on the image-based
    // editions): for short user names the word rule below doesn't apply, and the name was left in the paths.
    if !user.is_empty() {
        if let Ok(r) = regex::Regex::new(&format!(r"(?:/var)?/home/{}\b", regex::escape(user))) { t = r.replace_all(&t, "~").to_string(); }
    }
    let rules: [(&str, &str); 6] = [
        (r#"(?i)("?(?:access_token|refresh_token|id_token|token|password|passwd|psk|secret|cookie|authorization|session_?id|code)"?\s*[:=]\s*"?)[^\s",&}]{4,}"#, "$1[removed]"),
        (r"(?i)(bearer\s+)[A-Za-z0-9._~+/=-]{8,}", "$1[removed]"),
        (r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}", "[email]"),
        (r"\b7656119\d{10}\b", "[steam-id]"),
        (r"(?i)([?&](?:code|token|key|sig|signature)=)[^&\s]+", "$1[removed]"),
        (r"(?i)(ssid[\s:=]+)\S+", "$1[wifi]"),
    ];
    for (re, to) in rules { if let Ok(r) = regex::Regex::new(re) { t = r.replace_all(&t, to).to_string(); } }
    t
}

/// Send logs' "Decky plugin updates" section: ~/.local/state/nimbus/plugin-updates.json and the switch.
pub fn decky_plugin_updates() -> String {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".local/state"));
    let mut out = match std::fs::read_to_string(state.join("nimbus/plugin-updates.json")) {
        Ok(t) => t,
        Err(_) => "No plugin update check yet (the plugins are the ones built into this Hearth OS).".to_string(),
    };
    let auto = std::fs::read_to_string(crate::paths::home().join(".config/nimbus/plugin-updates.json")).unwrap_or_default();
    out.push_str(&format!("\nUpdate plugins automatically: {}", if auto.contains("\"auto\": true") || auto.contains("\"auto\":true") { "on" } else { "off" }));
    out
}

/// The report: about the device, Hearth's logs, and what the system says about the parts that usually go wrong
/// (controller service, power, gamescope, memory).
/// The deployments, without root and without asking for a password (logs.rs "System version").
pub const SYSTEM_VERSION_SH: &str = "if [ \"$(id -u)\" = 0 ] && command -v bootc >/dev/null 2>&1; then bootc status --format humanreadable 2>&1 || bootc status 2>&1; \
elif command -v rpm-ostree >/dev/null 2>&1; then rpm-ostree status 2>&1; \
elif command -v ostree >/dev/null 2>&1; then ostree admin status 2>&1; \
else echo 'no bootc, rpm-ostree or ostree here'; fi; ls /ostree/deploy/*/deploy 2>&1 | head -8";

/// The automatic fallback's state (logs.rs "Updates and the automatic fallback"): all readable without root.
pub const BOOT_FALLBACK_SH: &str = "grep -aE '^hearth_(tries|fellback)=' /boot/grub2/grubenv 2>&1; \
for f in /var/lib/hearth/boot-fallback.json /var/lib/hearth/boot-good.json; do echo \"$f: $(cat \"$f\" 2>&1)\"; done; \
ls /etc/hearth/no-boot-guard /etc/hearth/no-auto-update /run/ostree/staged-deployment 2>/dev/null; \
for b in -1 0; do echo \"--- start $b\"; journalctl -b \"$b\" --no-pager -o short-iso -n 60 -u hearth-boot-guard -u hearth-boot-good -u ostree-finalize-staged -u hearth-bls-grub -u bootc-fetch-apply-updates -t hearth-boot-guard 2>&1 | tail -60; done";

pub fn report(version: &str) -> String { report_about(version, "") }

/// The same, with what the person said happened: a time in it ("froze at 9:30 pm") puts those minutes first (Hearth from scratch).
pub fn report_about(version: &str, note: &str) -> String {
    let data = crate::paths::data_dir();
    let run = PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into()));
    let mut info = crate::sysinfo::info(Path::new("/")); info["version"] = json!(version); info["host"] = json!("rust");
    // The account's user name (what to type at a sign-in prompt), and its full name when it has one.
    let user = std::env::var("USER").unwrap_or_default();
    info["user"] = json!(user);
    if let Some(full) = full_name(&user) { info["userFullName"] = json!(full); }
    let mut out = format!("Hearth logs · {} · Hearth {version}\n\n", chrono::Local::now().format("%Y-%m-%d %H:%M"));
    // Hearth from scratch: the one log everything goes into, what went wrong and the last minutes first (none elsewhere).
    out.push_str(&crate::lastlogs::one_log(note));
    let mut section = |title: &str, body: String| { out.push_str(&format!("\n===== {title} =====\n{}\n", body.trim_end())); };
    section("About this device", serde_json::to_string_pretty(&info).unwrap_or_default());
    section("OS", std::fs::read_to_string("/etc/os-release").unwrap_or_default());
    // Hearth from scratch: how the last start ended, its crash and hang logs (hearth-init keeps them; none elsewhere).
    for (title, body) in crate::lastlogs::sections(Path::new("/run/hearth"), Path::new("/data/system/log")) { section(title, body); }
    // Hearth app updates (appchannel.rs): which Hearth runs (an update or the built-in one), its marks, the last check
    // and why Hearth last went back to the built-in version.
    section("Hearth app updates", crate::appchannel::report());
    // 1.18: every Hearth part updates from the Hearth Store into ~/.local/share/hearth/parts/<id>/<version>; which
    // Store copy each one runs (the owner's Remote Play log, Dec 4, showed only the built-in Hearth version).
    section("Hearth Store updates in use", sh(STORE_PARTS_SH));
    // Hearth Link and PC Remote Play (the owner's "couldn't reach" logs, Dec 4): Hearth Link's own view of each PC,
    // the Hearth network's (the owner, Dec 11: everything on the Hearth network), Tailscale's while it's there, and Hearth
    // Link's journal this start.
    section("Hearth Link, the Hearth network and PC Remote Play", cap(&sh(LINK_SH), 60_000));
    // Decky plugin updates (hearth-decky plugins-*, docs/PLUGIN-UPDATES.md): installed versions, built-in or downloaded,
    // the last check, the last error and any plugin that was put back because it didn't load.
    section("Decky plugin updates", decky_plugin_updates());
    // Which Game Mode you picked (Steam's or Hearth's, docs/HEARTH-GAME-MODE.md) and, when Hearth Game Mode didn't start
    // this sign-in, why (the session opened Steam Game Mode or Mantel instead) and whether it's paused.
    section("Game Mode choice", crate::game_mode_choice::report());
    // bootc status needs root ("This command must be executed as the root user" in every report) and Hearth OS on
    // Debian has no rpm-ostree ("rpm-ostree: not found"): as you, ostree's own status (read-only, no root needed);
    // bootc only when the report runs as root, rpm-ostree only where it's installed.
    section("System version (bootc)", sh(SYSTEM_VERSION_SH));
    // Why an update didn't start (bug hunt: "downloads updates but doesn't boot into them"): the automatic fallback's
    // count and whether it went back (hearth-boot-guard), and what the fallback, ostree's finalizing of a staged
    // update and the boot menu said this start and the one before.
    section("Updates and the automatic fallback", sh(BOOT_FALLBACK_SH));
    // Hearth's log: the controller input lines first (the jumping-selection reports), then the newest lines.
    // Thousands of identical "library.downloads ok" lines from the old Electron app are left out.
    if let Ok(t) = std::fs::read_to_string(data.join("bridge.log")) {
        let spam = regex::Regex::new(r"^\d\d:\d\d:\d\d library\.(downloads|get) ok \d+ms$").unwrap();
        let lines: Vec<&str> = t.lines().filter(|l| !spam.is_match(l)).collect();
        let input: Vec<&str> = lines.iter().copied().filter(|l| l.contains(" input ") && !l.contains("art cache")).collect();
        let keep = |v: &[&str], n: usize| -> String { let skip = v.len().saturating_sub(n); let mut o = if skip > 0 { format!("[… {skip} older lines left out …]\n") } else { String::new() }; o.push_str(&v[skip..].join("\n")); o };
        if !input.is_empty() { section("Controller input (newest last)", keep(&input, 400)); }
        section("Hearth log", keep(&lines, 1500));
    }
    // Which Hearth Store parts are installed, and their versions (the owner's Dec 9, 2026 report: nothing said which
    // session, Mantel or desktop a PC was really running).
    {
        let parts = crate::paths::home().join(".local/share/hearth/parts");
        let mut rows: Vec<String> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&parts) {
            for e in rd.flatten() {
                let id = e.file_name().to_string_lossy().to_string();
                let v: serde_json::Value = std::fs::read_to_string(e.path().join("part.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::Value::Null);
                rows.push(format!("{id} {} (made for Hearth OS {})", v["version"].as_str().unwrap_or("?"), v["os"].as_str().unwrap_or("?")));
            }
        }
        rows.sort();
        section("Hearth Store parts installed", if rows.is_empty() { "none: everything is the copy built into Hearth OS".to_string() } else { rows.join("\n") });
    }
    for (f, name) in [(data.join("session.log"), "Session log"), (run.join("nimbus-shell.log"), "Desktop shell log"), (data.join("pad.log"), "Desktop controller helper (hearth-pad)"),
                      (data.join("labwc.log"), "Desktop Mode compositor (labwc)"),
                      // Firebox, the default compositor (nimbus-session's run_firebox writes its own messages here). The
                      // owner's NVIDIA PC, Dec 12, 2026: Firebox ended 3 s after starting and Send logs didn't say why.
                      (data.join("firebox.log"), "Desktop Mode compositor (Firebox)"),
                      // The screens Desktop Mode sets at every start (Settings › Display saves it; a "--off" line keeps a
                      // screen off). The owner's cooler LCD (DP-3) kept going dark and no report showed this file.
                      (crate::paths::home().join(".config/nimbus/display.sh"), "Saved screen layout (display.sh, run at every Desktop Mode start)"),
                      // Steam Game Mode's gamescope (nimbus-session keeps its own messages here; the owner's Dec 9, 2026
                      // report: gamescope crashed at once and nothing said why).
                      (data.join("gamescope.log"), "Steam Game Mode's gamescope (its own messages)"),
                      (data.join("console.log"), "What the session's programs printed (kept off the screen)"),
                      // 1.14: Mantel on KWin (nimbus-session's run_kwin), and the bridge between them.
                      (data.join("kwin.log"), "Desktop Mode compositor (KWin)"),
                      // 2.0 preview on 1.14: Firehold's compositor (nimbus-session's run_firehold).
                      (data.join("firehold.log"), "Desktop Mode compositor (Firehold preview, firehold-comp)"),
                      (run.join("hearth-kwin-bridge.log"), "Mantel's KWin bridge (hearth-kwin-bridge)"),
                      (data.join("briefcase.log"), "Hearth Files: Briefcase auto-sync"),
                      (std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| crate::paths::home().join(".local/state")).join("nimbus/settings-events.log"),
                       "Settings restored or kept aside (docs/SETTINGS-PERSISTENCE.md)")] {
        if let Ok(t) = std::fs::read_to_string(&f) { section(name, tail(&t, 400)); }
    }
    // 1.14 (the owner, Nov 16: Jellyfin "keeps stopping" in Server mode, and after a restart Server mode showed only
    // the mouse pointer): Server mode's own log, its dashboard's log (this start, and the one kept from the start
    // before), and the home server's services (Jellyfin, Ollama, ComfyUI, the voices) and Ithil's brain, which reports never had.
    {
        let mut body = String::new();
        for (f, name) in [(data.join("server-mode.log"), "server-mode.log"), (data.join("server-dash.log"), "the dashboard, this start"),
                          (data.join("server-dash.log.old"), "the dashboard, the start before"), (run.join("hearth-server-dash-failed"), "why the dashboard gave up")] {
            if let Ok(t) = std::fs::read_to_string(&f) { body.push_str(&format!("--- {name}:\n{}\n\n", tail(&t, 200))); }
        }
        // Jellyfin, Ollama (AI chat, and Ithil's brain with it), ComfyUI and the voices: each one's state and journal,
        // this start and the one before; what Server mode paused (yours or its own rules); Ithil's brain as the dashboard
        // reads it (the owner, Nov 16: "Ithil's brain is not loading").
        body.push_str(&sh("for u in hearth-jellyfin hearth-ollama hearth-comfyui hearth-kokoro; do \
              systemctl cat $u.service >/dev/null 2>&1 || continue; echo \"--- $u:\"; \
              systemctl show $u.service -p ActiveState,SubState,Result,NRestarts,ExecMainStatus,ActiveEnterTimestamp,InactiveEnterTimestamp 2>/dev/null; \
              echo '(this start)'; journalctl -b -u $u --no-pager -o short-iso 2>/dev/null | grep -v -E '\\[INF\\]|level=INFO' | tail -40; \
              echo '(the start before)'; journalctl -b -1 -u $u --no-pager -o short-iso 2>/dev/null | grep -v -E '\\[INF\\]|level=INFO' | tail -20; echo; \
            done; \
            echo '--- what started, paused or stopped them (this start):'; journalctl -b --no-pager -o short-iso 2>/dev/null | grep -i -E 'jellyfin|ollama|comfyui|kokoro' | grep -v -E 'hearth-(jellyfin|ollama|comfyui|kokoro)\\[|\\[INF\\]|level=INFO' | tail -40"));
        // Colibri (1.14, the second AI engine): your own user service, its download and install units, and what
        // hearth-colibri says (engine, model, download, speed; no keys: Colibri has none here).
        body.push_str(&sh("if systemctl --user cat hearth-colibri.service >/dev/null 2>&1; then \
              echo '--- hearth-colibri (your user service):'; \
              systemctl --user show hearth-colibri.service hearth-colibri.timer -p Id,ActiveState,SubState,Result,NRestarts,ExecMainStatus,UnitFileState,ActiveEnterTimestamp,InactiveEnterTimestamp 2>/dev/null; \
              echo '(this start)'; journalctl --user -b -u hearth-colibri.service --no-pager -o short-iso 2>/dev/null | tail -60; \
              echo '(the start before)'; journalctl --user -b -1 -u hearth-colibri.service --no-pager -o short-iso 2>/dev/null | tail -20; \
              echo '(downloads and installs)'; journalctl --user -b --no-pager -o short-iso 2>/dev/null | grep -E 'hearth-colibri-(download|install)' | tail -30; \
              echo '(what hearth-colibri says)'; timeout 20 python3 /usr/share/nimbus/desktop/shell/hearth-colibri status 2>&1 | head -c 3000; echo; \
              tail -n 40 \"${XDG_DATA_HOME:-$HOME/.local/share}/hearth/colibri/setup/logs/install.log\" 2>/dev/null; echo; fi"));
        let helper = "/usr/share/nimbus/desktop/shell/hearth-server-mode";
        if Path::new(helper).exists() {
            body.push_str(&format!("\n--- Server mode's status:\n{}\n--- Ithil's brain (what the dashboard reads):\n{}\n",
                tail(&sh(&format!("timeout 20 python3 {helper} status 2>&1")), 120), tail(&sh(&format!("timeout 20 python3 {helper} ithil-brain 24 2>&1 | head -c 4000")), 60)));
        }
        if !body.trim().is_empty() { section("Server mode and its services", body); }
    }
    // Settings › AI's "What Hearth checked" (hearth-ai-check status: which AI answers, each engine and device, the
    // model for writing, problems in plain words). Read only; it prints no keys.
    {
        let helper = crate::paths::desktop_dir().join("shell/hearth-ai-check");
        if helper.exists() {
            section("AI: what Hearth checked (Settings › AI)", cap(&sh(&format!("timeout 25 python3 '{}' status 2>&1", helper.display())), 6000));
        }
    }
    // The older desktops (1.13's KDE Plasma and GNOME, Hearth Plasma, Hearth GNOME and Hearth COSMIC): each one's own log
    // if an old one is still there, and whether Quickshell is there.
    {
        let mut body = format!("quickshell: {}\n", sh("command -v quickshell || echo 'not installed'").trim());
        for (f, name) in DESKTOP_LOGS {
            if let Ok(t) = std::fs::read_to_string(data.join(f)) { body.push_str(&format!("\n--- {name} ({f}):\n{}\n", tail(&t, 150))); }
        }
        section("Desktop Mode: the older desktops (KDE Plasma, GNOME, Hearth Plasma, COSMIC)", body);
    }
    // Hearth Theater (docs/THEATER.md): its own log (start, the renderer and graphics it got, pages that loaded or
    // failed, the controller pointer), when it has been opened on this device.
    {
        let f = crate::theater::log_file();
        if crate::theater::command().is_some() || f.exists() {
            let body = match std::fs::read_to_string(&f) {
                Ok(t) => tail(&t, 400),
                Err(_) => "(no theater.log: Theater hasn't been opened since it started keeping one)".into(),
            };
            let chromium = if crate::theater::electron_in(Path::new("/")).is_some() { "there" } else { "missing (Theater can't open)" };
            let copy = std::fs::read_to_string(crate::paths::home().join(".local/share/hearth/parts/hearth-theater/part.json")).ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.get("version").and_then(|x| x.as_str()).map(|x| format!("the Hearth Store's {x} (the built-in one if it fails)")))
                .unwrap_or_else(|| "the built-in one".into());
            section("Hearth Theater", format!("Hearth's Chromium (draws Theater): {chromium}\nTheater that opens: {copy}\n\n{body}"));
        }
    }
    // Which engine draws Hearth's screens (docs/RENDERERS.md), and the Qt renderer's own log (Experimental).
    {
        let qt = std::fs::read_to_string(data.join("hearth-qml.log")).map(|t| tail(&t, 300)).unwrap_or_else(|_| "(no hearth-qml.log: the Qt renderer hasn't run)".into());
        section("Renderer", format!("{}\n\nQt renderer log (hearth-qml.log):\n{}", serde_json::to_string_pretty(&crate::renderer::status()).unwrap_or_default(), qt));
    }
    // Hearth Input (controller layouts for keyboard-and-mouse games): what the mapper did, and what it's doing now
    // (its controllers, whether it holds them, the layout running, its last error).
    {
        let log = std::fs::read_to_string(data.join("input.log")).map(|t| tail(&t, 300)).unwrap_or_else(|_| "(no input.log: Hearth Input hasn't run in Game Mode)".into());
        let status = sh(&format!("python3 '{}' status", crate::paths::desktop_dir().join("shell/hearth-input").display()));
        // Not running is normal outside Game Mode: said plainly, not as an error (it was listed under "Problems found").
        let status = if status.contains("isn't running") { "not running right now (it runs in Game Mode)".to_string() } else { status };
        let layouts = std::fs::read_dir(crate::input_map::dir()).map(|d| d.filter_map(Result::ok).filter_map(|e| {
            let v: Value = std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice(&b).ok())?;
            Some(format!("{}: {}", e.file_name().to_string_lossy().trim_end_matches(".json"), v["layout"].as_str().unwrap_or("?")))
        }).collect::<Vec<_>>().join("\n")).unwrap_or_default();
        section("Hearth Input (controller layouts)", format!("Now: {}\n\nGames with a layout chosen:\n{}\n\nIts log:\n{}", status.trim(), if layouts.is_empty() { "(none)".into() } else { layouts }, log));
    }
    // The installer USB: the install screens' own log and the installer session's log (a report sent from there may
    // come from another account, so the installer user's files are read directly).
    if Path::new("/etc/hearth-live").exists() {
        for (f, name) in [("/var/home/liveuser/.local/share/nimbus/bridge.log", "Installer: Hearth log"), ("/var/home/liveuser/hearth-installer.log", "Installer: session log"),
                          ("/home/liveuser/.local/share/nimbus/bridge.log", "Installer: Hearth log"), ("/home/liveuser/hearth-installer.log", "Installer: session log")] {
            if f.starts_with("/home/") && Path::new("/var/home/liveuser").exists() { continue; }
            if let Ok(t) = std::fs::read_to_string(f) { section(name, tail(&t, 600)); }
        }
    }
    // Multi-seat: how it's set up and what the split-screen host did (labwc's version and warnings, its rules).
    if Path::new(crate::multiplay::SEATS).exists() && (data.join("seat-host.log").exists() || Path::new("/etc/hearth/seats.json").exists() || run.join("hearth-seat-host").exists()) {
        let host_log = std::fs::read_to_string(data.join("seat-host.log")).map(|t| tail(&t, 200)).unwrap_or_else(|_| "(none yet)".into());
        let rules = std::fs::read_to_string(run.join("hearth-seat-host/rc.xml")).unwrap_or_else(|_| "(not running)".into());
        section("Multi-seat", format!("{}\n\nSplit-screen host log:\n{}\n\nHost window rules:\n{}",
            cap(&sh(&format!("{} status", crate::multiplay::SEATS)), 8000), host_log, cap(&rules, 6000)));
    }
    // Couch Co-op and Multi-seat's "Player N, press A": the controllers each helper can see (and why it leaves the
    // others out), and the listener's own log (multiplay.log: what it saw at each try, which controller pressed).
    let pads_log = data.join("multiplay.log");
    if pads_log.exists() || data.join("coop").exists() || Path::new("/etc/hearth/seats.json").exists() {
        let log = std::fs::read_to_string(&pads_log).map(|t| tail(&t, 150)).unwrap_or_else(|_| "(none yet)".into());
        let mut seen = String::new();
        if Path::new(crate::multiplay::COOP).exists() {
            seen.push_str(&format!("Couch Co-op sees: {}\n\n", cap(&sh(&format!("python3 {} pads", crate::multiplay::COOP)), 6000).trim()));
        }
        if Path::new(crate::multiplay::SEATS).exists() {
            seen.push_str(&format!("Multi-seat sees: {}\n\n", cap(&sh(&format!("python3 {} pads", crate::multiplay::SEATS)), 6000).trim()));
        }
        section("Player controllers (press A to join)", format!("{seen}Listener log:\n{log}"));
    }
    // Couch Co-op: the session (or how the last one failed), the split screen's labwc log and each player's log (their
    // nested gamescope and game: a player whose window closed at once says why here).
    if Path::new(crate::multiplay::COOP).exists() && (data.join("coop").exists() || run.join("hearth-coop").exists() || run.join("hearth-coop-last.json").exists()) {
        let labwc = std::fs::read_to_string(run.join("hearth-coop/labwc.log")).map(|t| tail(&t, 80)).unwrap_or_else(|_| "(none)".into());
        let last = std::fs::read_to_string(run.join("hearth-coop-last.json")).unwrap_or_else(|_| "(none)".into());
        let mut players = String::new();
        for n in 1..=4 {
            let f = data.join("coop/players").join(n.to_string()).join("last-run.log");
            if let Ok(t) = std::fs::read_to_string(&f) { players.push_str(&format!("--- player {n}\n{}\n", tail(&t, 80))); }
        }
        section("Couch Co-op", format!("Now: {}\n\nLast failed start: {}\n\nSplit screen (labwc) log:\n{}\n\nPlayers' logs (gamescope and the game):\n{}",
            cap(&sh(&format!("python3 {} status", crate::multiplay::COOP)), 4000).trim(), cap(&last, 6000), labwc,
            if players.is_empty() { "(none yet)".to_string() } else { cap(&players, 24000) }));
    }
    // What's busy: the processor (top processes) and, on Nvidia, the graphics card (for "it feels sluggish").
    section("Processor and graphics load", sh("top -b -n 1 -w 160 2>/dev/null | head -24 || ps -eo pcpu=,comm= --sort=-pcpu | head -15; \
        [ -e /proc/driver/nvidia/version ] && command -v nvidia-smi >/dev/null && { echo; nvidia-smi --query-gpu=name,utilization.gpu,utilization.memory,memory.used,memory.total,clocks.gr,clocks.max.gr,pstate,power.draw --format=csv; echo; nvidia-smi --query-compute-apps=pid,process_name,used_memory --format=csv; } || true"));
    section("Memory", sh("free -m; echo; ps -eo rss=,comm= --sort=-rss | head -25 | awk '{printf \"%7.0f MB  %s\\n\", $1/1024, $2}'"));
    // 1.14 (the owner's laptop, Nov 16: 3.4 GB free but 23 MB "available", kswapd busy all the time): the kernel's
    // memory values in use, which files set them, and Hearth's memory settings, so a "keep this much free" that's too
    // much for the PC shows.
    section("Memory settings in use", sh("for k in swappiness watermark_scale_factor min_free_kbytes watermark_boost_factor page-cluster; do printf '%s = %s\\n' \"vm.$k\" \"$(cat /proc/sys/vm/$k 2>/dev/null)\"; done; echo; grep -rsH -E 'vm\\.(swappiness|watermark|min_free)' /etc/sysctl.d /run/sysctl.d /usr/local/lib/sysctl.d /usr/lib/sysctl.d 2>/dev/null | head -20; echo; cat /etc/hearth/memory.json 2>/dev/null | head -40; echo; grep -E 'MemFree|MemAvailable|SwapCached|Zswap|Shmem:' /proc/meminfo"));
    section("Games and processes", sh("ps -eo pid,ppid,stat,etime,comm --sort=start_time | tail -60"));
    // Steam: the folders Hearth looks in, the one it uses, its account file's counts (no names or ids), the games'
    // records per library, the owned-games list and Steam's processes (steam::report).
    let steam_on = std::fs::read(data.join("library.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|v| v["sources"]["steam"] != Value::Bool(false)).unwrap_or(true);
    section("Steam", crate::steam::report(&crate::paths::home(), steam_on));
    section("Steam Game Mode (Decky plugin)", decky_report(Path::new("/"), &crate::paths::home(),
        &sh("for u in \"hearth-decky@$(id -un).service\" hearth-decky.service plugin_loader.service; do printf '%s: ' \"$u\"; systemctl is-active \"$u\" 2>/dev/null || true; done")));
    // Steam's own logs (native and Flathub Steam): game launches and what stopped them ("games won't start in
    // Steam Game Mode"), only the launch, compatibility and error lines, no account lines.
    // Hearth Mods (docs/MODS.md): every step of the last modded starts (what ran, exit codes, the program's output),
    // its worker's own output, and Proton's log of the last modded start (PROTON_LOG, mods/logs/steam-<app>.log).
    {
        let d = data.join("mods").join("logs");
        let mut body = String::new();
        for (f, n) in [("launch.log", 200), ("worker.log", 120)] {
            if let Ok(t) = std::fs::read_to_string(d.join(f)) { body.push_str(&format!("--- {f}\n{}\n\n", tail(&t, n))); }
        }
        let mut protons: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.file_name().map(|n| { let n = n.to_string_lossy(); n.starts_with("steam-") && n.ends_with(".log") }).unwrap_or(false))
            .filter_map(|p| std::fs::metadata(&p).and_then(|m| m.modified()).ok().map(|t| (t, p))).collect();
        protons.sort();
        if let Some((_, p)) = protons.last() {
            if let Ok(t) = std::fs::read_to_string(p) { body.push_str(&format!("--- Proton's log of the last modded start ({}; its errors and what it loaded, without trace and fixme lines)\n{}\n", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), cap(&proton_summary(&t), 60_000))); }
        }
        if !body.is_empty() { section("Hearth Mods (modded starts)", body); }
    }
    // Games Hearth started with Proton (GOG, Epic…): hearth-proton-run's and Proton's output of the newest starts (stores.rs launch_log).
    {
        let d = data.join("launch-logs");
        let mut logs: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.extension().map(|e| e == "log").unwrap_or(false))
            .filter_map(|p| std::fs::metadata(&p).and_then(|m| m.modified()).ok().map(|t| (t, p))).collect();
        logs.sort();
        let mut body = String::new();
        for (_, p) in logs.iter().rev().take(3) {
            if let Ok(t) = std::fs::read_to_string(p) { body.push_str(&format!("--- {}\n{}\n\n", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), cap(&tail(&t, 80), 20_000))); }
        }
        if !body.is_empty() { section("Game starts (Proton's output, newest first)", body); }
    }
    // Windows apps (docs/WINDOWS-APPS.md, hearth-winapps report): each app (installed or not, its Proton, program, last
    // start and the end of its last log), the Protons on the device, the built-in GE-Proton and Vulkan for DXVK.
    // A Windows app that "isn't working" left nothing here before (Unigine Heaven on a laptop, Hearth 1.7.0).
    {
        let helper = crate::paths::desktop_dir().join("shell/hearth-winapps");
        if helper.is_file() {
            let h = helper.display().to_string();
            section("Windows apps", crate::system::run_timeout("python3", &[h.as_str(), "report"], Duration::from_secs(25))
                .unwrap_or_else(|e| format!("({e})")));
        }
    }
    section("Steam's own logs (game launches)", sh("for d in \"$HOME/.local/share/Steam/logs\" \"$HOME/.steam/debian-installation/logs\" \"$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam/logs\"; do \
        for f in console_log.txt console-linux.txt compat_log.txt; do [ -s \"$d/$f\" ] || continue; echo \"--- $d/$f\" | sed \"s|$HOME|~|\"; \
        grep -aiE 'gameaction|launch|appid|compat|pressure|xwayland|display|exited|error|fail|proton|reaper' \"$d/$f\" | grep -aivE 'account|login|password|token|steamid|persona' | tail -120; done; done"));
    section("Storage (drives and space)", crate::diskspace::report());
    section("Power (hearth-power)", sh(&format!("python3 '{}' status", crate::paths::desktop_dir().join("shell/hearth-power").display())));
    // "Pressing power turns the screen off but the fans keep running": whether it really slept, how deeply, who
    // handles the power button and who holds sleep off (SLEEP_SH).
    section("Sleep", sh(&format!("{{ {SLEEP_SH} }}")));
    // Flatpak and Bazaar (Hearth OS's app store; Hearth's own store is archived): what Settings › Apps sees (can your
    // own Flatpak folder be used, is Bazaar installed, hearth-flatpak-setup's last run), the Flathub remotes (yours and
    // the system's) and who owns the folders flatpak writes to (a folder owned by root or an old account makes
    // `flatpak --user` fail with "permission denied").
    section("App store (Bazaar and Flatpak)", sh(&format!("{{ python3 '{}' status; echo; echo '--- flatpak'; flatpak --version; \
        echo '--- remotes (yours)'; flatpak remotes --user --show-details; echo '--- remotes (system)'; flatpak remotes --system --show-details; \
        echo '--- who owns the folders'; for d in \"$HOME\" \"$HOME/.local\" \"$HOME/.local/share\" \"$HOME/.local/share/flatpak\" \"$HOME/.local/share/flatpak/repo\" \"$HOME/.local/share/flatpak/appstream\" \"$HOME/.cache\" \"$HOME/.config\"; do stat -c '%U (%u):%G %a %F %n' \"$d\"; done; \
        echo '--- not yours inside ~/.local/share/flatpak (first 20)'; find \"$HOME/.local/share/flatpak\" -maxdepth 4 ! -user \"$(id -u)\" 2>/dev/null | head -20; \
        echo '--- Bazaar'; flatpak info io.github.kolunmi.Bazaar 2>&1 | head -12; flatpak override --system --show io.github.kolunmi.Bazaar 2>&1; \
        echo '--- installing Bazaar (hearth-flatpak-setup)'; journalctl -b --no-pager -n 25 -u hearth-flatpak-setup; \
        echo '--- the boot-time repair'; journalctl -b --no-pager -n 15 -u hearth-home-repair; }} 2>&1",
        crate::paths::desktop_dir().join("shell/hearth-flatpak").display())));
    // Hearth's Debian box (.deb files through Distrobox): whether it's made, what's installed through Hearth.
    section("Debian box (.deb packages)", sh(&format!("{{ python3 '{0}' status --quick; python3 '{0}' list; distrobox --version; podman --version; grep \"^$(id -un):\" /etc/subuid /etc/subgid; }} 2>&1",
        crate::paths::desktop_dir().join("shell/hearth-debbox").display())));
    // Keeping Quick Resume games through turning off and restarting (hibernation): whether it's available and why
    // not (power.hibernateStatus, with what it looked at), Nvidia's sleep helpers, and the last hibernations.
    section("Quick Resume through turning off (hibernation)", format!("{}\n\n{}",
        serde_json::to_string_pretty(&crate::power::hibernate_status()).unwrap_or_default(),
        sh("cat /proc/swaps; echo; tr ' ' '\\n' </proc/cmdline | grep -E '^(resume|resume_offset|nvidia)'; echo; ls /run/systemd/sleep.conf.d 2>/dev/null; \
            systemctl is-enabled nvidia-suspend.service nvidia-hibernate.service nvidia-resume.service 2>&1 | paste -sd' '; \
            journalctl -b -1 --no-pager -n 30 -u systemd-hibernate.service -u nvidia-hibernate.service 2>/dev/null | tail -30; \
            journalctl -b --no-pager -n 40 -u systemd-hibernate.service -u nvidia-hibernate.service -u nvidia-resume.service -u systemd-hibernate-resume.service 2>/dev/null | tail -40")));
    section("Controllers (InputPlumber)", sh("busctl --system list --no-legend 2>/dev/null | grep -q '^org.shadowblip.InputPlumber ' || { echo 'InputPlumber isn'\\''t running on this device'; exit 0; }; busctl --system --list tree org.shadowblip.InputPlumber | head -40; for d in $(busctl --system --list tree org.shadowblip.InputPlumber | grep -o '/org/shadowblip/InputPlumber/CompositeDevice[0-9]*' | sort -u); do echo \"$d\"; busctl --system get-property org.shadowblip.InputPlumber $d org.shadowblip.Input.CompositeDevice Name InterceptMode ProfileName 2>&1 | sed 's/^/  /'; done"));
    section("Controllers and power (Handheld Daemon)", crate::hhd::report());
    // Quick Access over games (Handheld Daemon's overlay app, hearth-overlay): its own log (the fonts it was given,
    // which page it loaded and whether that page's text shows), and fontconfig as the system sees it. Quick Access
    // came up with no text at all on an Nvidia PC (0.6.5): Chromium's own fontconfig found no font.
    if Path::new("/usr/share/nimbus/desktop/shell/hearth-overlay").exists() || run.join("hearth-overlay.log").exists() {
        let log = std::fs::read_to_string(run.join("hearth-overlay.log")).map(|t| tail(&t, 120)).unwrap_or_else(|_| "(no hearth-overlay.log: Handheld Daemon hasn't started Quick Access in Game Mode this boot)".into());
        let fc = sh("{ rpm -q fontconfig 2>/dev/null || fc-match --version; echo \"sans-serif: $(fc-match sans-serif)\"; echo \"Sans: $(fc-match Sans)\"; echo \"fonts: $(fc-list | wc -l)\"; \
            for f in 48-guessfamily 48-spacing 49-sansserif; do [ -e /etc/fonts/conf.d/$f.conf ] && echo \"conf.d/$f.conf -> $(readlink -f /etc/fonts/conf.d/$f.conf) ($(rpm -qf /etc/fonts/conf.d/$f.conf 2>/dev/null || dpkg -S /etc/fonts/conf.d/$f.conf 2>/dev/null | cut -d: -f1))\"; done; \
            echo \"overlay's fonts.conf: $(ls -l \"${XDG_RUNTIME_DIR:-/tmp}/hearth-overlay-fonts/fonts.conf\" 2>&1)\"; echo \"caches: $(ls -d ~/.cache/hearth-overlay/* ~/.cache/fontconfig 2>&1 | tr '\\n' ' ')\"; } 2>&1");
        section("Quick Access over games (overlay app)", format!("{}\n\nFonts (the system's fontconfig):\n{}", log, fc.trim_end()));
    }
    // Long enough for an external screen's whole mode list (it was cut at 300 characters, in the middle of it).
    section("gamescope", sh("xprop -root | grep -E '^GAMESCOPE|^GAMESCOPECTRL' | cut -c1-4000"));
    // "My TV does 144 Hz but Game Mode shows 60": what gamescope, the kernel and the TV itself (its EDID) say, and
    // which driver and options the link was made with. Enough to tell a TV that only offered HDMI 2.0 rates from a
    // driver that didn't make the HDMI 2.1 fast link (FRL), or a mode Hearth chose.
    section("Screen: modes and what it says it can do (EDID)", sh(&format!("{{ {SCREEN_SH} }}")));
    section("Graphics driver and the screen link", sh(&format!("{{ {DRIVER_SH} }}")));
    // 1.11: the desktop shell's own memory and CPU every 10 minutes (hearth-shell-health), to catch a slow leak.
    section("Desktop shell health (memory and CPU over time)", sh("tail -n 80 \"${XDG_STATE_HOME:-$HOME/.local/state}/hearth/shell-health.log\" 2>/dev/null || echo 'no samples yet'"));
    section("Sound (PipeWire)", sh("echo \"RealtimeKit (sound priority): $(busctl --system status org.freedesktop.RealtimeKit1 >/dev/null 2>&1 && echo running || echo missing)\"; \
        echo; pactl info 2>&1 | grep -E 'Server Name|Default Sink|Default Sample'; echo; pw-metadata -n settings 0 2>&1 | grep -E 'clock' ; \
        echo; echo '--- outputs'; pactl list short sinks 2>&1; echo; echo '--- what is playing'; pactl list short sink-inputs 2>&1; \
        echo; echo '--- priority of the sound programs'; ps -eLo pid,cls,rtprio,ni,comm 2>/dev/null | grep -E 'pipewire|wireplumber|data-loop' | head -12; \
        echo; echo '--- sound messages (this boot)'; journalctl --user -b --no-pager -o short -u pipewire -u pipewire-pulse -u wireplumber 2>&1 | grep -viE 'SEND_OBJECT_MESSAGE' | tail -40"));
    section("Sound and touch hardware", sh(&format!("{{ {HARDWARE_SH} }}")));
    section("Bluetooth", sh("bluetoothctl devices; bluetoothctl show | grep -E 'Powered|Discoverable|Pairable'"));
    section("System journal: controllers, power, display (this boot)", cap(&sh("journalctl -b --no-pager -n 400 -u inputplumber -u hhd -u steamos-manager -u powerstation -u bluetooth -u tuned -u tuned-ppd"), 80_000));
    section("System journal: errors (this boot)", cap(&without_dump_details(&sh("journalctl -b --no-pager -p err -n 400")), 80_000));
    section("Your session's journal (this boot)", cap(&without_dump_details(&sh("journalctl --user -b --no-pager -n 800")), 150_000));
    let out = redact(&out, &user, &crate::paths::home().to_string_lossy());
    crate::lastlogs::cleaned(&out).unwrap_or(out)
}

/// The account's full name from /etc/passwd (the comment field before the first comma), if it has one.
fn full_name(user: &str) -> Option<String> {
    let pw = std::fs::read_to_string("/etc/passwd").ok()?;
    pw.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 4 && f[0] == user).then(|| f[4].split(',').next().unwrap_or("").trim().to_string()).filter(|n| !n.is_empty())
    })
}

/// Saves the report in the home folder: Hearth-logs-<date>.txt
pub fn save(version: &str) -> Result<(PathBuf, String), String> { save_about(version, "") }

fn save_about(version: &str, note: &str) -> Result<(PathBuf, String), String> {
    let text = report_about(version, note);
    let file = crate::paths::home().join(format!("Hearth-logs-{}.txt", chrono::Local::now().format("%Y-%m-%d-%H-%M")));
    std::fs::write(&file, &text).map_err(|e| format!("Couldn't save the logs: {e}"))?;
    Ok((file, text))
}

/// Saves it in the home folder, and a copy on each USB drive or SD card plugged in: {path, copies: [...]}.
pub fn send(version: &str) -> Result<Value, String> { send_about(version, "") }

fn send_about(version: &str, note: &str) -> Result<Value, String> {
    let (file, _) = save_about(version, note)?;
    let name = file.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_default();
    let mut copies = vec![];
    for base in [PathBuf::from("/run/media").join(&user), PathBuf::from("/media").join(&user)] {
        for d in std::fs::read_dir(&base).into_iter().flatten().flatten() {
            let to = d.path().join(&name);
            if std::fs::copy(&file, &to).is_ok() { copies.push(to.to_string_lossy().to_string()); }
        }
    }
    Ok(json!({"path": file.to_string_lossy(), "copies": copies}))
}

/// A report made to fit in `max` bytes: the biggest section other than Hearth's own (device, Hearth log, session
/// log) loses its oldest lines first, again and again; Hearth's log only as a last resort. (It used to cut from
/// the start of Hearth's log, and a journal full of crash dumps left no Hearth log at all.)
pub fn fit(text: &str, max: usize) -> String {
    if text.len() <= max { return text.to_string(); }
    let mut parts: Vec<(String, String)> = Vec::new();   // (header line, body)
    let mut head = String::new();
    for (i, chunk) in text.split("\n===== ").enumerate() {
        if i == 0 { head = chunk.to_string(); continue; }
        let (title, body) = chunk.split_once('\n').unwrap_or((chunk, ""));
        parts.push((title.to_string(), body.to_string()));
    }
    let own = |t: &str| t.starts_with("About this device") || t.starts_with("Hearth log") || t.starts_with("What went wrong") || t.starts_with("The last minutes") || t.starts_with("The minutes around") || t.starts_with("Session log") || t.starts_with("OS ")
        || t.starts_with("How the last start ended") || t.starts_with("The kernel's last words");
    // (what was left out is said at the top: 100 letters for each part it was taken from)
    let max = max.saturating_sub(1500);
    let before: Vec<usize> = parts.iter().map(|p| p.1.len()).collect();
    let total = |p: &[(String, String)]| head.len() + p.iter().map(|(t, b)| t.len() + b.len() + 8).sum::<usize>();
    for round in 0..40 {
        let size = total(&parts);
        if size <= max { break; }
        let over = size - max;
        let pick = parts.iter().enumerate().filter(|(_, (t, b))| (round >= 20 || !own(t)) && b.len() > 2100).max_by_key(|(_, (_, b))| b.len()).map(|(i, _)| i);
        let Some(i) = pick else { break };
        let body = &parts[i].1;
        let keep = body.len().saturating_sub(over.max(body.len() / 4)).max(2000.min(body.len()));
        parts[i].1 = cap(body, keep);
    }
    let mut cut: Vec<(usize, &str)> = parts.iter().zip(&before).map(|(p, n)| (n.saturating_sub(p.1.len()) / 1024, p.0.trim_end_matches(['=', ' ']))).filter(|c| c.0 > 0).collect();
    cut.sort_by_key(|c| std::cmp::Reverse(c.0));
    let mut out = head.clone();
    if !cut.is_empty() {
        let all: usize = cut.iter().map(|c| c.0).sum();
        let list: Vec<String> = cut.iter().take(10).map(|(n, t)| format!("{n} KB of \"{}\"", t.chars().take(80).collect::<String>())).collect();
        out.push_str(&format!("\nLeft out, because no more can be sent at once ({all} KB, always the oldest lines): {}{}. The file in the home folder has all of it.\n", list.join(", "), if cut.len() > 10 { ", and a little of others" } else { "" }));
    }
    for (t, b) in parts { out.push_str("\n===== "); out.push_str(&t); out.push('\n'); out.push_str(&b); }
    out
}

/// Hearth OS's bug-report service (the same server as the player counter).
pub const SERVICE: &str = "https://hearth-counter.game305-cl.workers.dev";
const MAX_SEND: usize = 600_000;

/// Saves (as above) and sends: {path, copies, code, url}. Too-long logs lose your session's journal first, then
/// their oldest lines.
/// A note for an HTTP header: printable ASCII kept, everything else percent-encoded (UTF-8), at most 1000 bytes in.
pub fn header_note(note: &str) -> String {
    let mut n = note.trim().to_string();
    if n.len() > 1000 { let mut c = 1000; while !n.is_char_boundary(c) { c -= 1; } n.truncate(c); }
    let mut out = String::new();
    for b in n.bytes() {
        if b.is_ascii_alphanumeric() || b" -_.~!*'()".contains(&b) { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); }
    }
    out
}

pub fn send_to_developer(version: &str, kind: &str) -> Result<Value, String> { send_to_developer_note(version, kind, "") }
/// The same, with the person's note ("What happened?"): it goes with the logs as X-Hearth-Note.
pub fn send_to_developer_note(version: &str, kind: &str, note: &str) -> Result<Value, String> {
    crate::watchdog::long_task();   // asked for from the page: up to a minute on purpose
    send_report(version, kind, note)
}
/// The same, from the fail-safe's own thread (which mustn't mark the stuck request as slow on purpose).
pub fn send_report(version: &str, kind: &str, note: &str) -> Result<Value, String> {
    let mut out = send_about(version, note)?;
    let path = out["path"].as_str().unwrap_or("").to_string();
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let text = fit(&text, MAX_SEND);
    let tmp = std::env::temp_dir().join(format!("hearth-send-{}.txt", std::process::id()));
    std::fs::write(&tmp, &text).map_err(|e| e.to_string())?;
    let note_h = format!("X-Hearth-Note: {}", header_note(note));
    let ver_h = format!("X-Hearth-Version: {version}");
    let kind_h = format!("X-Hearth-Kind: {kind}");
    let data = format!("@{}", tmp.to_string_lossy());
    let url = format!("{SERVICE}/v1/logs");
    let mut args: Vec<&str> = vec!["-sS", "-m", "60", "-X", "POST", "-H", "Content-Type: text/plain; charset=utf-8", "-H", &ver_h, "-H", &kind_h];
    if !note.trim().is_empty() { args.push("-H"); args.push(&note_h); }
    args.extend(["--data-binary", &data, &url]);
    let r = crate::system::run_timeout("curl", &args, Duration::from_secs(70));
    let _ = std::fs::remove_file(&tmp);
    let reply: Value = r.ok().and_then(|t| serde_json::from_str(t.trim()).ok()).unwrap_or(Value::Null);
    let code = reply["code"].as_str().ok_or_else(|| format!("Saved to {path}, but sending didn't work{}. Check the internet connection and try again.",
        reply["error"].as_str().map(|e| format!(" ({e})")).unwrap_or_default()))?;
    out["code"] = json!(code);
    out["url"] = json!(format!("{SERVICE}/v1/logs/{code}"));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_fit_in_a_header() {
        assert_eq!(header_note("  Game froze  "), "Game froze");
        assert_eq!(header_note("a\nb"), "a%0Ab");
        assert_eq!(header_note("é"), "%C3%A9");
        assert_eq!(header_note("x: y"), "x%3A y");
        assert!(header_note(&"é".repeat(800)).len() <= 3000);
    }
    #[test]
    fn takes_out_personal_details() {
        let t = redact("home /home/sam/x refresh_token=abcdef123456 mail sam.smith@gmail.com id 76561198012345678 Bearer abcdefghijkl sam logged in, ssid: CasaWifi",
                       "sam", "/home/sam");
        assert!(!t.contains("/home/sam"), "{t}");
        assert!(!t.contains("abcdef123456") && !t.contains("gmail") && !t.contains("76561198012345678") && !t.contains("abcdefghijkl") && !t.contains("CasaWifi"), "{t}");
        // The user name stays in (the owner, Dec 10: he needed his dad's to sign in); only the home path becomes ~.
        assert!(t.contains("sam logged in") && !t.contains("[user]"), "{t}");
        assert_eq!(tail("a\nb\nc", 2), "[… 1 older lines left out …]\nb\nc");
        let t = redact("steam at /home/jo/.steam and /var/home/jo/Games, not /home/joan", "jo", "/var/home/jo");
        assert_eq!(t, "steam at ~/.steam and ~/Games, not /home/joan");
    }
    #[test]
    fn screen_sections_keep_their_output() {
        // sh() gives only an error line when the script's last command fails (grep finding nothing): both end in true.
        for s in [SCREEN_SH, DRIVER_SH, SLEEP_SH] { assert!(s.trim_end().ends_with("\ntrue"), "{s}"); }
        // The Sleep section: the states, the deep-sleep counters, who handles the power button, the inhibitors, the
        // wake sources, and the last sleeps with their lengths.
        for k in ["/sys/power/mem_sleep", "total_hw_sleep", "HandlePowerKey", "systemd-inhibit --list", "/proc/acpi/wakeup", "PM: suspend (entry|exit)", "journalctl -b -1 -k", "amd_pmc", "-t hearth-sleep", "/run/hearth-resumed"] {
            assert!(SLEEP_SH.contains(k), "{k}");
        }
        assert!(SCREEN_SH.contains("GAMESCOPE_DISPLAY_MODE_LIST_EXTERNAL") && SCREEN_SH.contains("edid-decode"));
        // sysfs's edid always says 0 bytes: a size test (-s) reported "(no EDID)" for every screen.
        assert!(!SCREEN_SH.contains("-s \"$c/edid\"") && SCREEN_SH.contains("hearth-screen list"));
        assert!(DRIVER_SH.contains("/proc/cmdline") && DRIVER_SH.contains("modinfo -F version nvidia") && DRIVER_SH.contains("driver_version"));
    }
    #[test]
    fn desktop_logs_are_the_ones_the_session_writes() {
        let session = include_str!("../../linux/session/nimbus-session");
        // None of the older desktops' logs is written any more (1.13's KDE Plasma and GNOME were retired in 1.14); a
        // report still shows old ones.
        for f in ["kde.log", "gnome.log", "plasma.log", "cosmic.log"] { assert!(!session.contains(&format!("/{f}\"")), "{f}"); }
        // 1.14: KWin's log is written by the session (run_kwin) and is in the report.
        assert!(session.contains("/kwin.log\""));
        assert!(include_str!("logs.rs").contains("data.join(\"kwin.log\")"));
        // The Firehold preview's log too.
        assert!(session.contains("/firehold.log\""));
        assert!(include_str!("logs.rs").contains("data.join(\"firehold.log\")"));
        // Firebox, the default compositor: the session writes firebox.log next to session.log, and Send logs has it
        // (the owner's NVIDIA PC, Dec 12, 2026: "firebox ended right after starting" and nothing said why).
        assert!(session.contains("/firebox.log\""));
        assert!(include_str!("logs.rs").contains("data.join(\"firebox.log\")"));
        // The saved screen layout too (a screen kept off shows as "--off" there).
        assert!(include_str!("logs.rs").contains(".config/nimbus/display.sh"));
        assert!(include_str!("../../linux/desktop/cosmic/hearth-cosmic").contains("cosmic-companion.log"));
    }
    #[test]
    fn decky_plugin_log_is_the_newest_and_says_what_is_installed() {
        let t = std::env::temp_dir().join(format!("hearth-logs-decky-{}", std::process::id()));
        let (root, home) = (t.join("root"), t.join("home"));
        let _ = std::fs::remove_dir_all(&t);
        let none = decky_report(&root, &home, "hearth-decky.service: inactive");
        assert!(none.contains("Decky installed: false") && none.contains("none found") && none.contains("hearth-decky.service: inactive"), "{none}");
        std::fs::create_dir_all(root.join("etc/systemd/system")).unwrap();
        std::fs::write(root.join(crate::steam_mode::HEARTH_UNIT), "").unwrap();
        let logs = home.join("homebrew/logs/Hearth");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("2026-10-01.log"), "old start\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(logs.join("2026-11-01.log"), "Hearth plugin ready\nart: not shown (page art: not a picture), 1 so far\n").unwrap();
        std::fs::create_dir_all(home.join("homebrew/settings/decky-hearth")).unwrap();
        std::fs::write(home.join("homebrew/settings/decky-hearth/errors.log"), "tkMenu: not found\n").unwrap();
        let r = decky_report(&root, &home, "");
        assert!(r.contains("Decky installed: true (via hearth)") && r.contains("Hearth Sync: false") && r.contains("old Hearth plugin still present: false"), "{r}");
        assert!(r.contains("art: not shown") && !r.contains("old start"), "the newest start's log: {r}");
        assert!(r.contains("tkMenu: not found"), "{r}");
        std::thread::sleep(std::time::Duration::from_millis(20));
        let sync = home.join("homebrew/logs/Hearth Sync");
        std::fs::create_dir_all(&sync).unwrap();
        std::fs::write(sync.join("2026-11-02.log"), "sync: 3 in Steam; added 3\n").unwrap();
        let r = decky_report(&root, &home, "");
        assert!(r.contains("--- Hearth Sync log") && r.contains("sync: 3 in Steam"), "{r}");
        let _ = std::fs::remove_dir_all(&t);
    }
    #[test]
    fn crash_dumps_shortened() {
        let j = "Oct 21 x systemd-coredump[1]: Process 5 (mangoapp) of user 1000 dumped core.\n    \n    Module libz.so.1 from rpm zlib\n    Module libx.so\n    Stack trace of thread 5:\n    #0 a\n    #1 b\nOct 21 y kernel: something else";
        let o = without_dump_details(j);
        assert!(o.contains("dumped core") && o.contains("#0 a") && o.contains("something else"));
        assert!(!o.contains("Module libz") && o.contains("2 lines of the crash dump left out"));
    }
    #[test]
    fn logs_name_the_sound_chips_and_dead_touchscreens() {
        let d = tempfile::tempdir().unwrap();
        let put = |p: &str, t: &str| {
            let f = d.path().join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        };
        put("class/dmi/id/sys_vendor", "HP\n");
        for (k, v) in [("class", "0x040100"), ("vendor", "0x8086"), ("device", "0x3198")] {
            put(&format!("bus/pci/devices/0000:00:0e.0/{k}"), v);
        }
        put("bus/acpi/devices/DLGS7219:00/status", "15\n");
        put("bus/i2c/devices/i2c-GTCH7503:00/name", "x");
        put("class/dmi/id/board_vendor", "Some Maker\n");
        put("class/dmi/id/board_name", "B760\n");
        for (k, v) in [("idVendor", "048d\n"), ("idProduct", "5702\n"), ("product", "Lights\n")] { put(&format!("bus/usb/devices/1-9/{k}"), v); }
        for l in ["ally:rgb:joystick_rings", "input3::capslock"] { put(&format!("class/leds/{l}/brightness"), "0"); }
        let out = sh(&format!("SYS='{}'; {HARDWARE_SH}", d.path().display()));
        for want in ["maker: HP", "0000:00:0e.0: 0x8086:0x3198", "DLGS7219:00 (status 15)", "i2c-GTCH7503:00: driver none", "board: Some Maker B760", "1-9: 048d:5702", "Lights", "ally:rgb:joystick_rings"] {
            assert!(out.contains(want), "{want} not in {out}");
        }
    }
    #[test]
    fn fits_without_losing_hearths_log() {
        let big = "x\n".repeat(400_000);
        let text = format!("Hearth logs\n\n===== About this device =====\n{{}}\n\n===== Hearth log =====\nnewest hearth line\n\n===== System journal: errors (this boot) =====\n{big}\n===== Your session's journal (this boot) =====\n{big}");
        let out = fit(&text, 100_000);
        assert!(out.len() <= 100_000 + 200, "{}", out.len());
        assert!(out.lines().take(4).any(|l| l.starts_with("Left out, because no more can be sent at once") && l.contains("KB of \"System journal: errors (this boot)\"")), "{}", &out[..400]);
        assert!(out.contains("newest hearth line") && out.contains("===== System journal: errors") && out.contains("===== Your session's journal"));
    }

    /// The owner's Remote Play log (Dec 4) didn't say which Store copies were running: now each part and its version.
    #[test]
    fn logs_name_the_store_copies_in_use() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("hearth-link")).unwrap();
        std::fs::write(d.path().join("hearth-link/part.json"), r#"{"id": "hearth-link", "version": "1.18.4", "os": "1.18"}"#).unwrap();
        let out = sh(&format!("HEARTH_PARTS='{}'; {STORE_PARTS_SH}", d.path().display()));
        assert!(out.contains("hearth-link") && out.contains("1.18.4"), "{out}");
        let out = sh(&format!("HEARTH_PARTS='{}/none'; {STORE_PARTS_SH}", d.path().display()));
        assert!(out.contains("built-in"), "{out}");
    }
}

/// Proton's log for Send logs: its first lines (the command, Proton's version) and then the last 300 lines without
/// trace and fixme lines. With only its tail kept, a modded Skyrim's log was hundreds of "trace:unwind" lines and
/// none of the errors that said why the game stopped (Nvidia PC, Tuxborn, 1.6).
pub fn proton_summary(t: &str) -> String {
    let noise = |l: &str| l.contains(":trace:") || l.contains("fixme:") || l.contains(":fixme:");
    let head: Vec<&str> = t.lines().filter(|l| !noise(l)).take(40).collect();
    let rest: Vec<&str> = t.lines().filter(|l| !noise(l)).skip(40).collect();
    let tail_n = rest.len().saturating_sub(300);
    let mut out = head.join("\n");
    if tail_n > 0 { out.push_str(&format!("\n[… {tail_n} lines left out …]")); }
    if !rest.is_empty() { out.push('\n'); out.push_str(&rest[tail_n..].join("\n")); }
    out
}

#[cfg(test)]
mod proton_summary_tests {
    #[test]
    fn errors_stay_noise_goes() {
        let mut t = String::from("Proton: skse64_loader.exe\n");
        for i in 0..2000 { t.push_str(&format!("54479.914:0128:012c:trace:unwind:RtlGrowFunctionTable 00000000039A1FB0, {i}\n")); }
        t.push_str("0128:fixme:ntdll:NtQuerySystemInformation info_class\n");
        t.push_str("0130:err:module:import_dll Library steam_api64.dll not found\n");
        let s = super::proton_summary(&t);
        assert!(s.contains("Proton: skse64_loader.exe") && s.contains("err:module:import_dll"), "{s}");
        assert!(!s.contains("trace:unwind") && !s.contains("fixme:"), "{s}");
    }
}
