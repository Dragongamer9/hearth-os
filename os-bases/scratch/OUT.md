# What stands between today and a first public version

Dec 26, 2026, from every branch's papers and runs. **Has to be done** first, then what can come after it. Nothing of this system is published, and the
version number is the owner's: there isn't one yet.

## Has to be done

| What | How it is | Who |
| --- | --- | --- |
| **One whole build, all green** | The last was green on Dec 26 (run 51971228375), before the Store, Steam, the move and Recovery were joined. One with those is going (52027563456): everything that has ended is green, the desktop's day and the short tests still run | the joining helper |
| **On a real PC** | Never started on one. Only that shows graphics, Wi-Fi, sleep, sound, controllers and Nvidia. From the USB stick first: it changes nothing on the PC | the owner, a stick, then his logs |
| **What can't be on it before others get it** | Films and pictures in HEVC and H.264: the programs' licenses allow it, patents are another matter (`PARITY.md`) | **the owner** (1) |
| **The licenses and the source** | Every part's license is kept in the system. All the source, 439 parts and 1,824 Rust ones (about 4.5 GB), was put together and is whole (52035988261); it isn't put anywhere | **the owner** says where (2) |
| **The old copies on GitHub** | Anybody signed in to GitHub can fetch what the test runs keep, a USB image too; the oldest without every license text | **the owner** (3) |
| **The download** | The run makes the USB image. There's no page for it, no checksum beside it and no place it's uploaded to; the one on hearthos.fun is still the Debian way's | nobody yet; uploading needs the owner's word |
| **Updates of the system** | Made ready by hand from a green run (`scratch-publish.yml`), signed with the Store's key, and tried in a virtual PC with a pretend key (`tests.d/84-publish.sh`). Never really run. They go out only from main, so this has to be on main first | the main session, on the owner's word and number |
| **Updates of Mantel, Settings, the Store and Files** | Refused here on purpose today: the ones in the Store don't know this system. Needs this work joined into bughunt, then one build for both systems, looked at and marked as running here ("Store updates" below) | hearth/scratch-home has the mark and the look; the join: the main session |
| **Secure Boot** | Has to be off. The download page and the installer have to say it, with how | the website: nobody yet |
| **The website's words** | It says "Debian today, our own Linux is coming", which is true until the day it's out. New words, the install guide and what it can't do yet are to be written | nobody yet; the owner reads them first |

## Joined next, none of them holds it up

| What | How it is | Branch |
| --- | --- | --- |
| Firmware updates; "Hearth OS" in every app | its quick run is green (52033529876); not in a whole build yet | scratch-out |
| Everyday faults (printers, Text after a crash) | done on the branch; its run is going | scratch-everyday |
| VPNs from work (L2TP, IPsec) | made; the test in a running system isn't green yet | scratch-parity |
| Home server | most of it runs in a virtual PC, a pretend UPS turning it off cleanly too; two of its tests are red (52032040992), being mended. A real UPS was never tried | scratch-home |
| In Debian's place, keeping your files | works in a virtual PC, also when the power goes; its pages are being made. **Never on a real PC, so not for others yet** | scratch-replace-pages |
| A drive with Btrfs (Previous versions of files) | a plan; nothing built. A PC installed before it stays as it is | scratch-parity, `BTRFS.md` |
| `.deb` and other packages made into `.hearth` | worked in a virtual PC (52030669051), the newest try is red; no page yet: that needs a picture | scratch-convert |

**Can wait, and is said where it matters:** hibernating, two people's games side by side, printers that need their maker's own driver, lights on a USB cable.

## Store updates, for whoever joins this into bughunt

- One entry in the Store's list for both systems, built on Debian 13. `"os"` stays as it is, or Debian PCs stop getting the update. What runs here too gets a mark of its own
  (`runsOn`), only after a look at what it asks for; a look that fails never stops a send for Debian.
- `/usr/share/nimbus/version` says `scratch`, and that's how programs know this system. **The public number must never be written there**; it needs a place of its own.
- Not tried yet: a real send with a mark. It goes with the next ordinary one after the join.

## The owner's to decide

1. **Films and pictures (HEVC, H.264)**: in it, something people Get, or out for now. Best asked of somebody who knows the law.
2. **The source**: up beside the download (simpler, nobody has to answer a letter), or promised in writing for three years.
3. **The test runs' copies**: keep them a shorter time and delete the old ones, or build in a private project (costs money).
4. **Who it's for first**: a test download for those who want to try it beside Debian, or in Debian's place at once. The papers point to the first: nobody's PC is moved until his own have been.
5. **Btrfs on new PCs before the first download, or after**: before means about 2,100 lines and at least two whole builds first (`BTRFS.md`); after means two kinds to look after for good.
6. **Secure Boot**: off for now (as today), or the way through Microsoft: his name, a paid certificate, weeks. Nobody else can do that part.
7. **The number, and the day.**
