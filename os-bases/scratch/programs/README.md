# The programs controls start (part 58)

Every control in Mantel, Settings, Files, Capture and the Task Manager that starts a program finds it here, or says it isn't there.
`../qt/programs.list` has them all with what's true of each; `../qt/programs.py` reads them from the source (QML, JavaScript, Python,
shell, Rust). A new one nobody listed, words a control no longer says, or a stand-in that isn't there fails `../tests.d/10-qt.sh`; one
that isn't in the started system fails `../checks.d/58-programs.sh`.

**hearth-handy** (`handy/`, Rust, one file of 3.7 MB under many names) has the small ones, each only as much as Hearth uses, in the words
its helpers read:

| Name | What it does |
| --- | --- |
| `ddcutil` | a screen's own brightness and standby over its cable (graphics cards' buses only) |
| `cec-ctl` | the TV on and off over HDMI |
| `boltctl`, `usbguard`, `lsusb` | Thunderbolt devices let in, USB devices kept blocked, and their names. `hearth-sys` does it as root after asking for the password (`plugged.rs`); udev tells it when one is plugged in, so nothing waits. A keyboard, a mouse, a hub and Hearth's own drive can't be blocked |
| `usb-printers` | printers and scanners on a cable that speak the network's language over it ("IPP over USB"): a door each on this PC, for CUPS and `scanimage`. Only while one is plugged in |
| `scanimage` | scanners that need no driver (AirScan/eSCL), on the network or a cable. Not SANE: older scanners that need a driver of their own don't work |
| `hunspell`, `zbarimg`, `wrestool`, `icotool`, `gcore`, `mokutil`, `dmidecode`, `ethtool`, `hdparm` | spelling, QR codes, a Windows program's icon, a dump file, Secure Boot, memory slots, waking over the network, a hard drive's rest |
| `orca` | the screen reader: Hearth's own, small. What has the keyboard, what's typed, where the cursor is. No braille, no moving through a web page by headings. Hearth's apps drawn with iced (Settings, Files, Store) don't tell anybody what's on them yet, so they stay silent |

**Built from their source** (`../recipes/list.d/58-programs.list`, licenses in `/usr/share/licenses`): Samba (file sharing only; it runs
only while something is shared, with the PC's name on the network from `hearth-sys share-name`), GVfs with wsdd and MTP (other PCs'
folders, Windows ones by themselves, phones on a cable), libfprint and fprintd, Tesseract (English), Poppler's tools, git, gocryptfs,
espeak-ng, vainfo, wayland-info, eglinfo, glxinfo, parted.

- **Fingerprints** follow `docs/FINGERPRINT.md`: off until turned on, beside the password, never in front of it.
- **Windows PCs find this one** by typing its name (`\\NAME`), not in their Network list: that needs two more doors in the firewall.
- **Hibernating isn't offered** (`data/no-hibernate`, `data/sleep.conf`). To come back, the saved memory has to be read before any disk is
  opened; hearth-init opens and may repair the data partition first, which would damage what the saved system still thinks is on it.
  An update's one try, zram and Nvidia's memory would have to be right too, and a 32 GB drive has no room for it. Sleep is there.
- **Not here, and said by the control**: `says` and `hidden` in `../qt/programs.list`. Printers that need a maker's driver, OpenCL and
  screens' color profiles (colord; Firebox doesn't use them) are among them.

Tests: `handy`'s and `hearth-sys`'s own; `hosts/linux/test/test_scratch_programs.py`; `test/programs_check.py` in the started system (another PC
in a network of its own reads and writes a shared folder, a pretend Windows PC, scanner and fingerprint reader); `test/person.py` on the
desktop. `over.sh` puts this part over a finished system, for the quick run (`scratch-programs-system.yml`; `scratch-programs-try.yml` builds the recipes).
**Only real parts can show**: a screen's and a TV's answers, a Thunderbolt dock, a printer on a cable, a real scanner and reader.
