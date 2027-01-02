# Checklist: the C: look in Lumen's Files and the Terminal (board 84)

Mockup: `docs/mockups/brackhorn/files-c-drive.png`. Okayed Jan 1, 2027. Files is in Brackhorn/Desktop (`apps/files`), the Terminal's commands are here.
Ticked from its tests and pictures; needs testing on a device.

- [x] At the side: Quick access with Downloads, Documents and what you pinned — Brackhorn/Desktop `apps/files/src/main.rs`: "fn sidebar"
- [x] At the side: This PC with Brackhorn (C:) and every drive by its letter, then Network with other PCs, then Trash — Brackhorn/Desktop `apps/files/src/main.rs`: "Brackhorn (C:)"
- [x] This PC: Folders, and Drives as cards with a bar, the room left, red when nearly full — Brackhorn/Desktop `apps/files/src/ui.rs`: "fn draw_pc"
- [x] An open folder of another PC is a drive too, from Z: down — Brackhorn/Desktop `apps/files/src/letters.rs`: "fn give"
- [x] The line below says how many drives — Brackhorn/Desktop `apps/files/src/letters.rs`: "fn status"
- [x] Brackhorn (C:) with Name, What it is, On Linux: Program Files, Program Files (x86), ProgramData, Users, Windows — Brackhorn/Desktop `apps/files/src/letters.rs`: "Your apps, a folder each"
- [x] The address says C:\ and takes C:\, D:\ and %APPDATA% typed — Brackhorn/Desktop `apps/files/src/letters.rs`: "pub fn real"
- [x] A file's menu: Copy path, Copy Linux path, Go to the real folder, Change drive letter, Properties, with its lines — Brackhorn/Desktop `apps/files/src/main.rs`: "Copy Linux path"
- [x] Terminal: the prompt is C:\Users\you> — `os-bases/scratch/parts.d/50-apps.sh`: "__hearth_at"
- [x] Terminal: cd D:\Red Road without quotes, dir as on Windows, copy says "1 file copied." — `hosts/linux/test/test_terminal_windows.py`: "test_typed_without_quotes"
