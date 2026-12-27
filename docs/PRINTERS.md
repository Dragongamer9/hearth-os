# 3D printers

Hearth's 3D printers live in one place, shared by every app (the owner, Dec 20, 2026: a new **Flashforge Adventurer
5M**, next to his **Anycubic Chiron**):

| Where | What it does |
|---|---|
| `hosts/linux/desktop/shell/hearth_printers.py` | The one helper: finds printers, pairs, reads live state, pause/resume/cancel/light, slices with OrcaSlicer, uploads and starts. Every app runs it. |
| Settings › Hearth › 3D printers (`cats/printers3d.rs`, `SetPrinters3D.qml`) | Add a printer (found, or by address), live state and camera, pause/resume/cancel (asks first), light, rename, remove (asks first), default, filament/layers/level-first, OrcaSlicer (Get it). |
| Hearth Forge › Send it to (`apps/forge/src/print.rs`) | "Adventurer 5M · print it" next to Hearth CAD's line, with its live state. Makes the STL, slices it for the 5M, shows a summary (time, filament, size in inches, printer) and prints only when you press Print. |
| Hearth Layout's Live block (`hosts/hearth-layout/src/made.rs`, reach `printer`) | A desktop block with the printer's camera and how far the print is ("Make a Live block" in Settings). |
| `hosts/hearth-ui/src/printers.rs` | The Rust side every app shares: writes the helper next to `hearth_settings_io.py` in `~/.local/share/hearth/printers`, runs it, and says its answers in US units (°F with °C beside, hours and minutes, inches, ounces and feet). |

Your list is `~/.config/nimbus/printers.json`, written only through `hearth_settings_io` (atomic, `.bak`, merged under
its lock: red flag 9). A new PC's list is empty (it had the owner's Chiron on it until Dec 26, 2026; a PC that saved something about its
printers before then keeps it), and reading it never writes it. Each
printer's **check code** is a password: it goes to the helper on stdin, is kept in the system's password store
(`secret-tool`, `hearth-app printers key <printer id>`, the same as Hearth Forge's Tripo3D key) and is never in a file,
on a command line or in a log. Every state on screen is read live from the printer with when it was read (red flag
18); a printer that's off, a wrong code, or cloud mode each say so in plain words with Try again (red flags 20, 22).

**Another make** (like the owner's Anycubic Chiron) is added by its name: Hearth Forge saves an STL for it, printed from
Hearth CAD or your own slicer. Hearth can't see its state over the network, and says that rather than guess.

## Once, on the printer and the PC

1. On the 5M's touch screen: **Settings** (the gear) › **Network**. Make sure it's on your Wi-Fi, then turn on
   **LAN-only mode** (on firmware 3.1.3 to 5.1.4 the local API answers only in LAN-only mode). Note its **IP
   address**, **serial number** and **check code** on that same page (some firmware labels the check code "Printer
   ID"; if pairing says the code is wrong, refresh it on the printer and type the new one).
2. On the PC: **Settings › Hearth › 3D printers › Find**. Press **Add** on the Adventurer 5M (or **Add by address**),
   type the check code, press **Pair**.
3. To print from Hearth Forge, **Get OrcaSlicer** (Settings › Hearth › 3D printers, or Forge offers it): it's the
   Flathub app `com.orcaslicer.OrcaSlicer` from the Hearth Store's Flatpak section. Nothing is installed by itself
   (red flag 15).

## How the Adventurer 5M talks (LAN-only mode)

Written from public descriptions; Hearth's code is its own (nothing copied from the projects below; their licences
are noted so that stays true).

### Local HTTP API, port 8898

Every request is a `POST` to `http://<ip>:8898<path>` with JSON `{"serialNumber": "...", "checkCode": "..."}`:

| Path | Hearth uses it for |
|---|---|
| `/detail` | live state: `status` (`ready`, `printing`, `pause`, `heating`, `completed`, `cancel`, `busy`, `error`; 5.x adds `cloud_slicing`, `sending`, `unzipping`), `printProgress` (**0.0–1.0, not a percentage**), `printLayer` / `targetPrintLayer`, `estimatedTime` (**seconds left**, frozen while paused), `printFileName`, `rightTemp`/`leftTemp` and their targets (nozzle, °C), `platTemp`/`platTargetTemp` (bed, °C), `lightStatus` (`open`/`close`), `cameraStreamUrl` (empty without a camera), `pid` (35 = 5M, 36 = 5M Pro), `firmwareVersion` |
| `/control` | `{"payload": {"cmd": "jobCtl_cmd", "args": {"jobID": "", "action": "pause" \| "continue" \| "cancel"}}}`; light: `{"cmd": "lightControl_cmd", "args": {"status": "open" \| "close"}}`. It answers Success to anything well-formed, so Hearth reads `/detail` again and says whether it took. |
| `/uploadGcode` | `multipart/form-data`, the file in the part `gcodeFile`, with headers `serialNumber`, `checkCode`, `fileSize` (bytes), `printNow` (`true`), `levelingBeforePrint` (Settings' "Level the bed before each print"). |
| `/product`, `/gcodeList`, `/gcodeThumb`, `/printGcode` | not used yet |

Answers: `{"code": 0, "message": "Success"}`; a wrong check code is code 1 "Access code is different"; a wrong serial
is code 1 "SN is different"; cloud mode is code -2 "Lan mode error"; `/printGcode` busy is code 2. Firmware 2.6.x has a
smaller API and closes 8898 in cloud mode.

### The older text channel, TCP 8899

Commands start with `~` and end with `\r\n`; answers end with a line `ok`. `~M601 S1` takes control first, `~M602`
gives it back. Hearth uses it only when port 8898 doesn't answer at all (never to get around a wrong check code):

| Command | Answer / use |
|---|---|
| `~M115` | Machine Type, Machine Name, Firmware, SN |
| `~M119` | `MachineStatus: READY / BUILDING_FROM_SD / BUILDING_COMPLETED / PAUSED`, `MoveMode`, `LED: 0/1`, `CurrentFile:` |
| `~M27` | `SD printing byte x/y`, `Layer: x/y` |
| `~M105` | `T0:cur/target B:cur/target` |
| `~M25` / `~M24` / `~M26` | pause / resume / stop |
| `~M146 r g b F0` | the light (no EEPROM wear, unlike M144/M145) |
| `~M28 <size> 0:/user/<name>`, raw bytes, `~M29`, then `~M23 0:/user/<name>` | upload and start (documented for older printers; on the 5M the HTTP upload is the one to use) |

### Finding it (UDP)

Any UDP packet to `225.0.0.9:19000`, `255.255.255.255:48899` (and the older `225.0.0.9:8899`) gets an answer back to
the sender. Newer firmware answers 276 bytes or more (big-endian): name at 0x00 (128 bytes), TCP port at 0x84, VID
0x86, PID 0x88 (0x23 = 5M, 0x24 = 5M Pro), status 0x8A (0 ready, 1 busy, 2 error), product type 0x8C, HTTP port 0x8E,
serial at 0x92 (128 bytes). A 140-byte answer is an older printer without a serial or HTTP API (Hearth lists it but
can't pair it).

### Camera

The 5M comes **without a camera** (Flashforge sells one to fit; the 5M Pro has one). With one, `/detail`'s
`cameraStreamUrl` is an MJPEG stream on port 8080 (`http://<ip>:8080/?action=stream`). Hearth takes the first whole
JPEG from it for Settings and the Live block (`~/.cache/hearth/printers/<id>-camera.jpg`).

## Slicing: OrcaSlicer's own command line and profiles

Hearth Forge exports the model as an STL (Settings' print options: solid, flat bottom, hollow), then
`hearth_printers.py slice` runs OrcaSlicer headless:

```
orca-slicer --slice 0 --load-settings "machine.json;process.json" --load-filaments filament.json \
  --allow-newer-file --outputdir out --export-3mf result.gcode.3mf model.stl
```

* **Found**: `orca-slicer` on the PATH (profiles in `../share/OrcaSlicer/resources/profiles`), else the Flathub app
  (`flatpak run [--user|--system] --filesystem=<job folder> com.orcaslicer.OrcaSlicer …`, profiles under its
  `flatpak info --show-location`). Without it: "OrcaSlicer isn't on this PC" with **Get it**.
* **Profiles** (OrcaSlicer `resources/profiles/Flashforge`, checked against OrcaSlicer's repository on Dec 20, 2026,
  profile set 02.04.00.17): printer `Flashforge Adventurer 5M 0.4 Nozzle` (5M Pro: `… 5M Pro 0.4 Nozzle`), process
  `0.20mm Standard @Flashforge AD5M 0.4 Nozzle` (also `0.12mm Fine`, `0.24mm Draft`), filament `Flashforge PLA Basic`
  (also PLA Matte, PETG Basic, HS PLA, ABS Basic, TPU 95A). They're chains (`inherits`), so Hearth fills each in from
  its parents (`fdm_adventurer5m_common` → `fdm_flashforge_common`, …) and hands OrcaSlicer complete files.
* **The summary** comes from the G-code OrcaSlicer wrote (`; estimated printing time (normal mode) = …`,
  `; filament used [g] = …`, `; filament used [mm] = …`), the model's own size (from the STL/3MF) and the printer's
  bed from its profile (220 × 220 × 220 mm = 8.66 in). It's shown in hours and minutes, ounces (grams beside), feet and
  inches. A model bigger than the bed isn't sent; nothing is ever sent over a print that's running.
* **Print** uploads with `printNow` and reads the state back.

Needs testing on the owner's printer (CI proves it against the pretend printer only): the exact multipart shape the
5M's firmware accepts, OrcaSlicer's Flatpak command name and profile folder, and the check-code label on his firmware.

## Tests

`hosts/linux/test/test_hearth_printers.py` (workflow `printers-test.yml`, and the pictures job's `printers3d.sh`)
runs the helper against `hosts/linux/test/fake_flashforge_5m.py`, a pretend 5M with its HTTP API, its TCP channel, its
discovery answer and a camera: finding, pairing, a wrong check code, the printer off, the code changed on the printer,
live state over HTTP and TCP, pause/resume/cancel/light over both, slicing with a stand-in OrcaSlicer over flattened
profiles, upload and start over both, never over a running print, never too big, rename/default/remove keeping
everything else, a damaged list never overwritten. Rust: `printers.rs` (units), `made.rs` (the printer block),
`printers3d.rs` (the block it makes).

## Sources

* Parallel-7, *flashforge-api-docs* (unofficial; wiki pages HTTP REST API, TCP Protocol, Discovery Protocol,
  Authentication, Adventurer 5M Series): https://github.com/Parallel-7/flashforge-api-docs — no licence stated, so used
  for facts only.
* Home Assistant integration *flashforge_adventurer5m* (ports 8898/8899/8080):
  https://github.com/JMcCumberIO/flashforge_adventurer5m
* OrcaSlicer: CLI reference https://www.orcaslicer.com/wiki/cli/cli_mode and
  https://www.orcaslicer.com/wiki/cli/cli_actions; Flashforge profiles in https://github.com/SoftFever/OrcaSlicer
  (`resources/profiles/Flashforge`, AGPL-3.0: Hearth reads the installed OrcaSlicer's own copy, it doesn't ship them);
  Flathub id `com.orcaslicer.OrcaSlicer` (named in OrcaSlicer's release notes).
* Printago's OrcaSlicer CLI notes (G-code 3MF contents, `--slice 0` = all plates): https://printago.io/blog/orca-slicer-cli-reference
* Flashforge: LAN-only mode and the printer ID / check code in the printer's network settings,
  https://flashforge.com/blogs/news/flashforge-5m-series-printing-tips-how-to-series-tutorial-volume-2 and
  https://www.flashforge.com/a/docs/orca-flashforge/orca-flashforge-quick-start-guide; the 5M has no camera,
  https://wiki.flashforge.com/en/Orca-Flashforge-and-Flashmaker/orca-flashforge-quick-start-guide
* Where the fields are on the screen (Settings › Network: IP, serial number, check code labelled "Printer ID"):
  https://printhq.io/docs/printers/flashforge
* Other open projects using the same local API (seen for the protocol only): OrcaMobile-Extended
  (https://github.com/kuribox/OrcaMobile-Extended), PrintGuard issue #219, printlog-bridge PR #122.
