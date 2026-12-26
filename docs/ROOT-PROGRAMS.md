# What each program may do as root

Written before any of them is moved to Rust (docs/RUST-MOVE.md). A Rust one may do exactly this and nothing more; everything
else is refused. `hosts/linux/test/test_root_programs.py` fails when a program has a command that isn't written here, when the
rules let someone run something this page doesn't say, or when an unknown command isn't refused.

Taken from each program's code (its commands) and its own description (the rest); the rules from
`/usr/share/polkit-1/rules.d`. How each command behaves hasn't been recorded or compared yet: that comes before a Rust one is written.

## Rules every one keeps

1. **Who asked** is `PKEXEC_UID`, never an argument.
2. **Input is checked again here**, whatever the page or the helper already checked: names, paths, numbers, devices.
3. **No shell.** Programs run from a list of arguments. (None of these uses `shell=True`; the two that start `sh` name a fixed script.)
4. **Nothing in a home folder is ever run as root.** The Store's copies of these are root-owned system parts; Mantel's own
   copy in your home is not. A Rust one must come from a root-owned folder and never look for a program, or a Python
   one to go back to, beside itself in a home folder or through the environment (`HEARTH_HELPERS_BIN`, `HEARTH_PY_FALLBACK`).
5. **Passwords and keys** come on stdin, go straight to the program that needs them, and are never printed, logged or kept in settings.
6. **A crash never does it twice.** Once something was changed, the Python one doesn't take over in the same go (`switch::done_once`).
7. **Nothing here may stop the PC from starting**; what touches starting, signing in, updating or recovering is moved last, on the owner's word.

## Who may run them

"You, at the PC": signed in at the device, in the active session, an administrator (`wheel`), no password asked.
"Password": an administrator's password every time.

| Program | Who |
|---|---|
| hearth-admin | You, at the PC. **Password** for: `write-file`, `user-type`, `user-add NAME admin`, `user-remove NAME delete-home`, any `usb-*` with `--allow-internal`, `decky-install`, `dvd-decoding-add`, `dvd-decoding-remove`, `firmware-update`, `firewall-off`, `firewall-allow`, `firewall-incoming`, every `system-part-*`, `deb-install`, `deb-remove`, `signin-session`, `driver-install`. **Never**: `files-*` |
| hearth-home-server-helper, hearth-storage-helper, hearth-ai-share-helper | You, at the PC |
| hearth-memory, hearth-hwset, hearth-screen-psr, hearth-diskguard, hearth-server-dns, hearth-server-rules | You, at the PC |
| hearth-link-firewall | You, at the PC |
| hearth-login-screen | You, at the PC, for `on` and `off` only |
| hearth-hwinfo | Anyone signed in at the PC, in the active session (it only reads) |
| hearth-files-admin | Its own rule: an administrator's password, kept a few minutes for this program only |
| hearth-lights-admin, and any other through pkexec | Password (the system's own default) |
| hearth-firewall, hearth-sysset-admin, hearth-usb, hearth-dvd-decoding, hearth-decky | Only through hearth-admin, or their own service |

Not a program, but also a rule: `hearth-decky@YOU.service` (start, stop, restart) and `hearth-side-game@YOU.service` (start, stop) by
you at the PC; and NetworkManager's own actions by `wheel` or `netdev` at the PC.

## What each may do

### hearth-admin
| Commands | What | What it refuses |
|---|---|---|
| `autologin` `hostname` `timezone` `ntp` `time-set` | sign-in at start, the PC's name, its clock | anything but on/off, a plain name, a zone the system has, a date while automatic time is off |
| `password` `confirm-password` `wifi-psk` | change your password, check it, show one saved Wi-Fi password | without your current password; a network that isn't an id |
| `user-add` `user-remove` `user-type` `user-picture` | accounts | yourself, a system account, the last administrator |
| `update-status` `update-check` `update` `update-pause` `auto-update` `rollback` | Hearth OS updates (bootc); they apply at your next restart | `rollback` while an update waits |
| `recovery-next-start` `boot-splash` `unlock` `move-to-new-os` `auto-move-to-debian` `signin-session` `oem-finish` | what the PC starts, and as whom | editions not on its list; `oem-finish` anywhere but on a new pre-installed PC |
| `system-part-install` `system-part-remove` `system-part-retry` | a root-owned part from the Store | an id Hearth doesn't name, a copy the signed list doesn't name |
| `deb-install` `deb-remove` `driver-install` | packages on the unlocked system | `driver-install`: anything but the firmware packages its page offers |
| `tdp-info` `tdp` `hibernate-setup` `hibernate-reboot` | the power limit, room to hibernate, one restart that keeps your games | |
| `printer-discover` `printer-add` `printer-remove` `printer-default` `printer-pause` `printer-resume` `printer-cancel-job` | printers (CUPS) | names and jobs not shaped like one |
| `journal-read` | the system's journal, read only | |
| `write-file` | replaces one existing regular file with what's on stdin, at most 32 MB | links, `..`, devices, files with a second name, `/proc`, `/sys`, `/dev`, `/run`. Everything else, `/etc` included, is allowed: the password is what guards it |
| `home-repair` | your own home's folders given back to you | any other account: it takes no arguments |
| `space-status` `space-grow` `space-clear-journal` `takeover-plan` `takeover-run` `import-scan` `import-run` `import-unmount` | other systems' space, and games on other drives | see hearth-space, hearth-takeover, hearth-import |
| `seats-setup` `seats-remove` `seats-acl` `seats-start` `seats-stop` | several people on one PC | see hearth-seats |
| `firewall-status` `firewall-on` `firewall-off` `firewall-allow` `firewall-remove` `firewall-incoming` | hands on to hearth-firewall | |
| `firmware-refresh` `firmware-update` `locale` `login-background` `lid` | hands on to hearth-sysset-admin | |
| `fingerprint-places` | hands on to hearth-fingerprint-pam | |
| `usb-check` `usb-raw` `usb-prepare` `usb-ventoy` `usb-finish` | hands on to hearth-usb | |
| `decky-install` `decky-remove` `decky-start` `decky-stop` `dvd-decoding-add` `dvd-decoding-remove` | hands on to hearth-decky, hearth-dvd-decoding | |

### hearth-home-server-helper
Runs the owner's backups and sharing. **Nothing may stop, recreate or lose a server app or its data.**

| Commands | What | What it writes |
|---|---|---|
| `apply` | the sharing, snapshots, backups, alerts, power and services your settings ask for, from JSON on stdin | `/etc/hearth/home-server.json`, `/etc/hearth/home-server.nft`, `/etc/samba/hearth-home-server.conf` and one `include` line in `smb.conf`, drop-ins for smbd and its own services, its timers |
| `smb-password` `person-add` `person-password` `person-remove` `person-folder` | sharing-only accounts: no login, no home. Removing one keeps its files. Only accounts Hearth made | Samba's passwords, accounts, `People/NAME` |
| `drives` `format-plan` `format` | drives and their health; format one. Needs both confirmations and the token `format-plan` gave; never the system's drive | the drive, a line in `/etc/fstab` |
| `snapshot` `alerts` `power` `services` `ups-status` `ups` | what its timers run | `/run/hearth`, `/var/lib/hearth` |
| `tailscale` `exit-node` `wol` | tailscaled on or off now, IP forwarding, wake from the network | `/etc/sysctl.d/99-hearth-exit-node.conf` |
| `backup-secret` `backup-forget` `backup` `backup-now` `backup-snapshots` `backup-restore` `restore-run` | backups with restic. A restore goes into a new folder, never over files; a forgotten job keeps its backup | `/etc/hearth/backup` (only root reads it) |
| `receive-add` `receive-remove` | codes for your other devices' backups; only their hash is kept | `/etc/hearth/backup-receiver` |
| `app-install` `install-run` `app-remove` `app-fix` `app-log` `svc` | Ollama and Jellyfin only: checked downloads; removing keeps models and libraries; `svc` stop, start, restart | `/var/lib/hearth/apps`, their drop-ins |
| `gpu-limit` `guard-reset` `remote-fw` | the graphics card's power cap, shares writable again after the ransomware guard, the remote desktop rule | `/run/hearth`, `/etc/hearth/remote-desktop.nft` |

Called with one of hearth-server-mode's commands (an older system hands those over by mistake), it passes the call on: as you
to the newest copy, **as root only to the system's own copy**.

### hearth-storage-helper
`smb` (`apply`, `off`), `smb-password`, `wol` and `restore-points` (`list`, `measure-start`, `measure`, `delete`, `delete-older`, `keep`, `set`, `auto-start`, `auto`, `sync`).
Folders must be the person's own (Home or a drive), never hidden ones. A kept restore point is never deleted. Writes Samba's
`hearth-storage.conf`, `/etc/hearth/restore-points.json`, its snapshot timer's drop-ins.

### hearth-hwset
`status`, `set`, `apply`, `drives`, `optimize`, `gamecores`, `plug`, `disk-health`, `space`, `cleanup`, `scrub`, `snapshot`, `snapshots`, `memory-info`, `app-rule`, `apprules`, `net-apply`.
Values are held to their ranges (`cpu.maxPct` 30-100, `battery.limit` 50-100). `cleanup` takes temporary files and caches, never yours. Writes
`/etc/hearth/hardware.json`, its own nftables table, `/sys` power values.

### hearth-memory
`status`, `apply`, `set`, `recommended`, `swapfile`, `never`, `checkpoint`, `adopt`, `extra`, `handover`, `guard`. `swapfile` always leaves 20 GB free. `guard` may close or
freeze one program when memory runs out, never one on your Never close list. Writes `/etc/hearth/memory.json`, `/var/swap`, and (keeping a `.bak`) the
test files it takes over in `/etc/sysctl.d`. It has no "are you root?" check of its own: the kernel's permissions stop it.

### hearth-files-admin
`files-mkdir`, `files-new-file`, `files-rename`, `files-delete`, `files-copy`, `files-move`, `files-chmod`, `files-chown`. Every step of a path is opened without following links. Refuses
what starts the PC or decides who's an administrator (`/boot`, `/efi`, `/usr`, `/sysroot`, `/etc/fstab`, `/etc/passwd`, `/etc/shadow`, `/etc/sudoers`,
`/etc/pam.d`, `/etc/polkit-1`, `/etc/systemd`, `/etc/ssh` and the others in its list), `/proc`, `/sys`, `/dev`, `/run`, and any top-level folder itself.

### hearth-firewall
`status`, `admin-status`, `on`, `off`, `allow`, `remove`, `incoming`. firewalld or ufw. Turning it on keeps SSH (when it runs), the Hearth network and Tailscale open.

### hearth-sysset-admin
`firmware-refresh`, `firmware-update`, `locale`, `user-type`, `login-background`, `lid`. Refuses the PC's own (UEFI) firmware, a language the system doesn't have, yourself and the last administrator. Never
restarts logind.

### hearth-usb
`check`, `raw`, `prepare`, `ventoy`, `finish`. One whole drive, on USB or removable, of the size and serial Disks showed; never one the system is on or that's in use. `ventoy`
runs only the release whose checksum is built in.

### hearth-server-dns
`status`, `run-dns`, `run-cache`, `start`, `watch`, `cache`, `store`, `cache-place`, `cache-empty`, `ads`, `ads-pause`, `allow`, `block`, `unblock`, `unallow`, `list`, `safe-search`, `device`. Two containers as root (AdGuard Home, LANCache). Emptying the cache
needs the word `sure`. Writes `/etc/hearth/server-dns.json`, `/var/lib/hearth/server-dns`, `/run/hearth/server-dns`.

### hearth-server-rules
`status`, `tick`, `fans`, `quiet-add`, `quiet-set`, `quiet-remove`, `while`, `rule-add`, `rule-set`, `rule-pause`, `rule-remove`. Fans are capped only while everything is under 75 °C and go back to the
firmware otherwise. Writes `/etc/hearth/server-rules.json`, `/run/hearth/server-rules`, fan values, one nftables limit.

### hearth-ai-share-helper
`firewall`, `firewall-load`, `firewall-default`. Only its own nftables table and `/etc/hearth/ai-share.nft`, for port 8189.

### hearth-link-firewall
`status`, `open`, `close` for `nearby`, `connect`, `hearth` or `smb`. Only those ports, only from addresses on the home network.

### hearth-lights-admin
`i2c`. Loads one kernel module and writes `/etc/modules-load.d/hearth-lights.conf`.

### hearth-hwinfo
No arguments. Reads four tables of the firmware's memory and slot list; never serial numbers. Writes nothing.

### hearth-dvd-decoding
`status`, `add`, `remove`. One package (libdvdcss) from one signed source.

### hearth-decky
`prepare`, `install`, `remove`, `start`, `stop`, `run` as root; as you: `plugins-status`, `plugins-check`, `plugins-update`, `plugins-auto`, `plugins-builtin`, `plugins-auto-set`, `plugins-new-set`. Not moving to Rust (a Decky part).

### hearth-diskguard
`status`, `boot`, `make`, `release`. One 2 GB file, `/var/lib/hearth/space-reserve`.

### hearth-screen-psr
`status`, `apply`, `set`, `notice`. Screen power saving on Intel laptops. Writes `/etc/hearth/screen-power.json`. No "are you root?" check of its own.

### hearth-login-screen
`status`, `preview`, `notice`, `select`, `watch`, `fallback`, `wait`, `run-greetd`, `run-text`, `text-config`, `on`, `off`. Decides who draws the login screen, with SDDM always there to go back to. Last to move.

## Worth knowing

- hearth-admin's own description says `driver-install` also takes `nvidia-open`, `nvidia-driver` and `intel-microcode`. The code refuses them and takes only its
  list of firmware packages. A Rust one follows the code; the description is old.
- Services that run as root without pkexec (hearth-dns-client, hearth-game-card, hearth-home-repair, hearth-hosts, hearth-machine-fit,
  hearth-flatpak-setup, hearth-clean-install, hearth-update-mirror, hearth-boot-*, hearth-oem-account, hearth-system-part, hearth-recovery) and the programs hearth-admin hands on to that aren't
  above (hearth-import, hearth-takeover, hearth-space, hearth-seats, hearth-boot-look, hearth-fingerprint-pam, hearth-signin-setup.py, hearth-unlock) are **not written down yet**. Each gets its part here before it's touched.
