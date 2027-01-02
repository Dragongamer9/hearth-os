# Update to Brackhorn from Hearth OS, without a USB stick (approved Jan 1, 2027)

Approved by the owner on Jan 1, 2027, 7:10 PM ("looks good yes"). Source: hearth-workspace hearth/mockups/2026-12-29-brackhorn-brand, boards 100 to 106. Pictures beside the boards: the branch hearth/update-app-out (scratch-update-app.yml); the setup's own: hearth/installer-out. Offered to nobody yet: his ROG Ally first. No release number: the owner picks it. The PC in the boards is an example.

Mockups: update-from-hearth/100-update-offer.png, update-from-hearth/101-update-check.png, update-from-hearth/102-update-secure-boot.png, update-from-hearth/103-update-downloading.png, update-from-hearth/104-update-restart.png, update-from-hearth/105-update-setting-up.png, update-from-hearth/106-update-back-on-hearth.png
Release: later

- [x] 100: the offer, with its three lines (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Brackhorn is here"
- [x] 100: Not now and Check this PC; checking changes nothing (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Checking changes nothing."
- [x] 101: room, parts and Secure Boot as they really are (needs testing on a device) — os-bases/scratch/move-app/src/words.rs: "Room on the drive"
- [x] 101: what doesn't come along, and Read more (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Read more"
- [x] 101: Download Brackhorn; the size is said here, where it's known, not on 100 (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Download Brackhorn"
- [x] 102: Secure Boot is on, Needed, and how (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Secure Boot is on"
- [x] 102: Check again, and Open the PC's settings, which restarts into them; the page opens by itself after (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Open the PC’s settings"
- [x] 103: the ring, how much of how much, and the time left (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Downloading Brackhorn"
- [x] 103: it goes on with the window closed, and says when it's ready (needs testing on a device) — os-bases/scratch/move-app/src/root.rs: "--wait"
- [x] 103: Stop and Close; only what Brackhorn signed is used (needs testing on a device) — os-bases/scratch/init/src/moving/memory.rs: "a list somebody changed"
- [x] 104: what happens, which programs are open, Later and Restart and set up (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Restart and set up"
- [x] 105: the setup's whole screen: ring, percent, time left, its five steps (needs testing on a device) — os-bases/scratch/install/app/src/pages.rs: "Setting up Brackhorn"
- [x] 105: the power line says what really happens: Hearth OS starts, and it can go on from there (needs testing on a device) — os-bases/scratch/install/app/src/pages.rs: "If the power goes"
- [x] 106: back on Hearth OS, what happened, as far as it's known (needs testing on a device) — os-bases/scratch/move-app/src/words.rs: "You’re back on Hearth OS"
- [x] 106: Send the log, Take Brackhorn off, Try once more (needs testing on a device) — os-bases/scratch/move-app/src/view.rs: "Take Brackhorn off"
