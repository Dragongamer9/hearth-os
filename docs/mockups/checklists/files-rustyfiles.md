# Hearth Files: what rustyfiles adds (approved by the owner Dec 2, 2026, 05:59: "Looks good")

Mockups: files-rustyfiles/files-rustyfiles-1-archives.png, files-rustyfiles/files-rustyfiles-2-directlook.png, files-rustyfiles/files-rustyfiles-3-rename-several.png, files-rustyfiles/files-rustyfiles-4-name-index.png, files-rustyfiles/files-rustyfiles-5-ferry.png, files-rustyfiles/files-rustyfiles-6-disk-usage.png, files-rustyfiles/files-rustyfiles-7-rules.png, files-rustyfiles/files-rustyfiles-8-controller.png
Release: next

The owner, Dec 2: "https://github.com/gelenmedya/rustyfiles Can we take this and make it our own?", "Fold it into our
file manager". rustyfiles is MIT (Özer Güzel); what's taken keeps its notice (hosts/hearth-ui/apps/files/LICENSES).
Sources: hearth-workspace hearth/mockups/2026-12-02-files-rustyfiles. Ships as Hearth Files Store updates.

## 1 · Archives open like folders

- [ ] ZIP, 7z, RAR, tar (gz, xz, zst, bz2) and ISO open like a folder; the address shows the archive and the folder inside it
- [ ] The banner: Inside a ZIP archive, changes are written into it as you make them (a copy kept until done), Undo takes them back
- [ ] Commands: Add files…, Rename, Delete, Extract all…, Extract to…, Copy (add, delete and rename for ZIP, 7z and tar)
- [ ] Columns: Name, Date modified, Type, Size / packed
- [ ] The pane: Kind, Packed, Unpacked, Items, Encrypted, Checked (every file's CRC); Extract all…, Test it; drag out to unpack, in to add
- [ ] Status bar: items here, in the archive, the selection with its packed size
- [ ] Locked archives (ZIP, 7z, RAR): "… is locked", the password box, Cancel / Open; forgotten when the archive closes
- [ ] New ZIP, 7z and tar.zst (Compress to)

## 2 · DirectLook

- [ ] Space opens it over the folder; the head: name, N of M, kind, size, length; Open with ▾, Share, Close
- [ ] Video and sound in its own player: play/pause, time, seek bar, length, volume, speed, full screen
- [ ] ◀ ▶ (and the arrow keys) go through the folder while it's open
- [ ] Pictures, text and code (coloured), what's in an archive
- [ ] A details card for everything else: icon, name, Kind, Size, Modified, Opens with
- [ ] It runs as its own program (a heavy video never slows Files)

## 3 · Rename several at once

- [ ] F2 with more than one picked opens "Rename N items"
- [ ] Steps in order, each movable and removable: Find and replace (match case, whole name, a pattern), Add a number (where, from, digits), Change case, Add the date taken (the file's date when there is none); + Add a step
- [ ] Extensions stay unless "Change extensions too" is ticked
- [ ] Before → after for every item, "and N more"
- [ ] A clash (same name as one already there) is shown in red and stops it: "1 clash: fix it to rename"
- [ ] Cancel, Rename N; one Undo puts them all back

## 4 · Search every drive

- [ ] Search in: Every drive (beside This folder and below); Kind, Date modified, Size, Look inside files
- [ ] Answers from the name index as you type: how many names and how long it took
- [ ] Results: Name (the match lit), Where, Date modified, Size; N found; the index's drives and "up to date" in the status bar
- [ ] Settings › Search: Keep a name index of your drives (names and folders only, built in the background), Drives it covers, Left out (hidden folders, caches, the Trash)
- [ ] The index follows changes as they happen

## 5 · Ferry

- [ ] Right-click › Send with Ferry › Nearby devices (paired / new)
- [ ] Settings › Ferry: the switch (off until turned on), this PC's name, the firewall port opened once through hearth-admin; Who can send to you (paired straight away, anyone else asks first)
- [ ] A device asking: "… wants to send you N files", what and how big, the pairing code; Decline, Accept once, Accept and pair
- [ ] Sending in the status bar: to whom, %, speed
- [ ] Encrypted device to device (QUIC, TLS 1.3), no server, no account

## 6 · Folder sizes and disk usage

- [ ] Calculate size on a folder, remembered
- [ ] Show disk usage on a folder or a drive: used of total, when it looked; Look again, Up a level, Move to Trash
- [ ] Biggest first with bars, beside a treemap; click a block to go into it

## 7 · Tidy a folder with rules

- [ ] Rules for a folder: name, If (name, extension, kind, size, age), Then (move, move into a folder from a pattern, rename, the Trash), on/off each; + New rule
- [ ] What a run would do now, item by item, nothing changed yet; nothing deleted for good or written over
- [ ] Close, Apply N changes; one Undo takes the run back
- [ ] Run by themselves: off until turned on

## 8 · With a controller

- [ ] An archive opens like a folder with A ("Inside the ZIP · N items")
- [ ] Y extracts; ☰ on a file: DirectLook, Extract here, Send with Ferry, Rename several, Show disk usage
- [ ] DirectLook with the controller: ◀ ▶ the next file, B closes
- [ ] Hints: A Open, Y Extract, X Pick, ☰ More, B Back, LB RB Pages, ⧉ Close
