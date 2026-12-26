# Home server on Hearth from scratch

What Hearth's home server on Debian sets up, what each thing needs here, and whether it runs. Read from the code on Dec 26, 2026
(`hearth-home-server`, its root helper, `hearth-server-apps`, `hearth-oss-server`, their services). The pages in Settings and the helpers are the
same ones; only what's under them differs.

**Run**: *not tried* until a virtual PC did it; then the test's name. `tests.d/52-store.sh` has three parts for it: `store-home` (drives, sharing,
people, snapshots, backups, alerts), `store-home-apps` (the servers), `store-home-ai`.
**Changes**: does it write while it's running? Then a move needs it stopped, and going back loses what was written here unless it's brought along.
**Back**: can Debian's copy open the data after this Hearth used it? "Same" means both run the same version of it.

## The PC's own parts

| What | Needs here | Where its things are | Changes | Back | Run |
| --- | --- | --- | --- | --- | --- |
| Shared folders (Samba) | Samba, in the system (`parts.d/58-programs.sh`) | `/etc/samba/`, the passwords in `/var/lib/samba/private/` | a password change; its small databases always | not known: compare the two Samba versions first | sharing one folder: `checks.d/58-programs.sh`; the rest not tried |
| People who only share | `useradd`; the group `hearth-share` | `/etc/passwd`, `/etc/shadow`, `/etc/group`, Samba's passwords | when one is added | same numbers needed on both | not tried |
| Tailscale | a Store program (`apps/extras.json`) | `/var/lib/tailscale` | its keys are renewed | one system at a time; after a renewal: to try | got, starts, waits for sign-in: part `store`. Signing in: never tried |
| Extra drives, mirrors | `parted`, `btrfs`; a place at `/var/mnt/NAME` (`hearth-drives kept`) | the lines marked `# hearth-home-server` in `/etc/fstab` | yes, it's the same drive for both | same drive, nothing to copy | not tried |
| Snapshots | Btrfs. **The system's own drive is ext4 here, so none for folders in Home** (the page says why) | `.hearth-snapshots` on that drive | hourly | yes | not tried |
| Backups | restic, a Store program; for the cloud and other devices rclone too | `/etc/hearth/backup/` (passwords, only root's), `/var/lib/hearth/home-server-backups.json` | each run | not known: compare the two restic versions first | not tried |
| Backups from other devices | rclone, Tailscale | `/etc/hearth/backup-receiver/`, the folder that was picked | yes | yes | not tried (needs a second device) |
| Folder sync (Syncthing) | a Store program | `~/.local/state/syncthing` or `~/.config/syncthing` (in Home) | always | not known: a newer one may change its list | not tried |
| Alerts, power, light mode, the ransomware guard | timers; the log answers `journalctl -t smbd_audit` | `/etc/hearth/home-server.json` and `/var/lib/hearth/home-server-*.json` | yes | same files | not tried |
| A UPS | **NUT isn't here.** The page says no UPS was found | `/etc/nut` | - | - | missing |
| Only through Hearth Link or Tailscale | `nft`, in the system | `/etc/hearth/home-server.nft` | - | yes | not tried |

## The servers

| Server | Runs as | Port | Its things | Changes | Back | Run |
| --- | --- | --- | --- | --- | --- | --- |
| Jellyfin | its maker's own program, as a user of its own | 8096 | `/var/lib/hearth/jellyfin` | always (its library) | no, once a newer one opened it: give it a copy | not tried |
| Vaultwarden, for Hearth Passwords | container `vaultwarden/server:1.34.3` | 8222 | `~/.local/share/hearth/vaultwarden` | always | same | answers: part `store-server` |
| Nextcloud, for Hearth Cloud | container `nextcloud:31-apache` | 8090 | `~/.local/share/hearth/nextcloud` | always | same version only; it never goes back a version | not tried |
| Home Assistant, for Hearth Home | container `home-assistant:2025.10` | 8123 | `~/.local/share/hearth/homeassistant` | always | same | not tried |
| Immich | three containers in a pod | 2283 | `~/Server apps/Immich` | always (Postgres) | only while neither is updated | not tried |
| Navidrome, ntfy, UrBackup, Vaultwarden (server apps) | containers | 4533, 2586, 55414, 8222 | `~/Server apps/NAME` | always | only while neither is updated | not tried |
| Minecraft, Horizon, Valheim, Terraria, Palworld | containers | the game's own | `~/Server apps/NAME`, backups in `World backups` | always | a world a newer game opened doesn't go back | not tried |
| Lancache and the home's DNS | containers, as root | 80, 443, 53 | `/etc/hearth/server-dns.json`, `/var/lib/hearth/server-dns` (the cache in it, unless another folder was picked) | always | the cache can be made again | not tried |

- **Passwords and keys**: `~/.local/state/nimbus/server-apps-secrets.json` and what's in each app's folder. Never printed, never in a log.
- **Containers' files belong to numbers from `/etc/subuid` and `/etc/subgid`**: the person's lines have to be Debian's exactly.
- **Podman's own store is this Hearth's own** (`~/.local/share/hearth/containers`, `/etc/containers/storage.rootless.conf.d`): Podman here is 6.2, Debian's is 5.4, and
  an older one mustn't find lists a newer one wrote. So the images are downloaded again here, once; what the apps keep isn't in there. Containers
  and named volumes somebody made by hand with Podman stay with Debian and have to be named in the look before a move.

## AI

No AI engine runs in a container with the graphics card, so nothing is needed to give Podman the card. They are ordinary programs that use Nvidia's own
driver (`libcuda`, `/dev/nvidia-uvm`), which comes with this Hearth's Nvidia layer (`games/nvidia-layer.sh`). **Only a real Nvidia PC can show that they
use the card.**

| Engine | Runs as | Port | Its things | Changes | Back | Run |
| --- | --- | --- | --- | --- | --- | --- |
| Ollama | its maker's program, as a user of its own | 11434 | the models: `/var/lib/hearth-ollama/models` (big) | when a model is got | yes, models are only files; or get them again | not tried |
| ComfyUI | Python in its own folder, PyTorch for CUDA 12.8 | 8188 | `~/ComfyUI` (its `venv` asks for `/usr/bin/python3`, 3.13 on both) | pictures, workflows | yes | not tried. Getting a new one needs Python's `ensurepip`, which was taken out of this system and is back in |
| Voices (Kokoro) | container, on the processor | 8880 | nothing to keep | no | yes | not tried |
| Voice Studio | Python in its own folder | 8890 | `~/.local/share/nimbus/voice-studio` | voices, finished work | yes | not tried |
| Colibri | its own program | 11440 | `~/.local/share/hearth/colibri` | models | yes | not tried |

## After a power cut, with nobody there

Shared folders, Jellyfin, Ollama, backups, alerts, Lancache and the home's DNS are the system's: they start with the PC. **The servers in containers, ComfyUI and Voice
Studio are the person's own**: they start a minute after that person signs in, on Debian and here. Two cases:

1. **"Sign in automatically" is on** (it is unless somebody turned it off, on Debian too): the PC signs in by itself after a power cut, and the servers follow.
   Nothing else is needed, except that the PC turns on by itself when the power is back, which is a setting in its firmware.
2. **It's off** (somebody wants a password on that PC), or the person signed out: those servers are off until somebody signs in.

**Here** (`init/src/serve.rs`, off until an administrator turns it on): `hearth-home-server serve-always on`. While that person isn't signed in, a small service manager runs
as them with their servers only, never before the screen is up. Signing in waits for nothing: it lets go at once, and the desktop's own timers start the servers again,
so they're away for about a minute then, and the same after signing out. It has no switch in Settings yet: that needs a picture and the owner's okay.

**On Debian** (not built; the owner's choice) it would be `loginctl enable-linger NAME`: systemd then starts that person's whole service manager with the PC and
never ends it. What could go wrong, from reading `os-bases/peppermint/build.sh` and the services:

- Everything that's switched on for the person starts at boot, not only servers: Hearth Link, Connect, the clock, disc notices, the mods folder, sound, and every timer
  (the Store's checks, the counter, saves). Harmless each, but they start without a screen, and what they learned then (no display) stays with them when somebody
  signs in later. Those that show something would have to be started again at sign-in, or be told to wait for the desktop.
- Signing out no longer ends the person's services, so something stuck stays stuck until a restart. Today signing out and in mends it.
- Saved passwords aren't open before a sign-in: a server that asks for one fails until then. None of Hearth's own does (their passwords are in files only the person can read).
- A drive that's encrypted asks for its password before anything starts, so such a PC doesn't come back alone at all. A locked home folder (Hearth has none) would be the same.
- A cleaner way there: a system service like the one here, with linger only to keep `/run/user`, that starts just the servers' timers. But systemd starts the
  person's manager as soon as linger is on, so it would need each other service held back (`ConditionPathExists` on a file the desktop makes): many files touched, on PCs that work today.
- **What to say to the owner**: on his home server, leaving "Sign in automatically" on gives him this today, with nothing changed. With a lock on the screen
  after a start, it could even stay private; that isn't there yet.
