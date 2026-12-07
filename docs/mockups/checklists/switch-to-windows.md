# Switch to Windows: Windows 11 in place of Linux, from Hearth, with no USB stick (approved Dec 7, 2026)

The owner, Dec 7: "Can we make an installer that installs windows on linux without needing a usb", "it would be to
swap to Windows from linux", "Lets do it, im going to move my PCs back to windows, and keep working on Hearth from
there", then "do it" to the boards. Sources: hearth-workspace `hearth/mockups/2026-12-07-switch-to-windows`. A Hearth
Store part people Get (red flag 15) with its own section in Settings (red flag 24). It erases a disk: nothing here is
ticked on CI alone; every part is tried on a spare PC first.

Mockups: switch-to-windows/switch-1-check.png, switch-to-windows/switch-2-save.png, switch-to-windows/switch-3-work.png, switch-to-windows/switch-4-confirm.png, switch-to-windows/switch-5-windows.png, switch-to-windows/switch-6-cant.png
Release: next

## 1 check
- [ ] Its own section "Switch to Windows" under Hearth, with the lead line (nothing changes until you confirm)
- [ ] The Start card with the time it takes and "you can cancel at any point before the restart"
- [ ] Checked live: it can run Windows 11 (processor, memory, TPM 2.0, UEFI)
- [ ] Checked live: room for the installer (9 GB)
- [ ] Checked live: a Windows license built into this PC (or says there isn't one)
- [ ] Checked live: plugged in and online; it won't start on battery alone
- [ ] The note that it erases Linux and everything on the disk

## 2 save (step 1 of 4)
- [ ] Keep: Documents, Pictures, Videos, Music, Desktop, Downloads, with their size (a switch)
- [ ] Keep: the game saves Hearth knows about, with their count and size (a switch)
- [ ] Keep: your Hearth settings and devices (a switch)
- [ ] Where: another of your PCs over Hearth Link, with its free space and whether there's enough room
- [ ] Where: a drive plugged into this PC (says when none is)
- [ ] Where: don't save anything
- [ ] Back, Save and continue, and how long it will take

## 3 work (step 2 of 4)
- [ ] "Nothing on this PC has changed yet"
- [ ] Your files saved, every file checked after copying
- [ ] Downloading Windows 11 from Microsoft: how much, how long, the speed, a bar
- [ ] Checking the download against Microsoft's checksum
- [ ] Setting up the installer on the PC's own disk (9 GB at the end; Linux isn't touched)
- [ ] Writing the answers for Windows Setup (name, language, time zone, Hearth for Windows)
- [ ] Cancel removes what was downloaded and leaves the PC exactly as it was

## 4 confirm (step 3 of 4)
- [ ] The warning: Linux and everything on the disk will be erased; no undo after the restart
- [ ] What was saved and where, with its size, checked
- [ ] What isn't saved and will be gone
- [ ] Windows 11 ready on this PC (downloaded and checked, its size and version)
- [ ] If Windows Setup fails: a Hearth rescue screen that can try again or put Linux's start back; never unable to start
- [ ] The disk: what's on it now and after
- [ ] Cancel, change nothing
- [ ] Hold A for 3 seconds to erase and switch; it restarts by itself

## 5 windows (step 4 of 4, on Windows)
- [ ] Windows 11 installed and turned on with the PC's license
- [ ] Hearth for Windows installed; your look, paired PCs and Remote play came with you
- [ ] Your files coming back from where they were saved: how much, how long, a bar
- [ ] The installer's 9 GB given back to Windows by itself
- [ ] Open Hearth, See what came back; the PC can be used meanwhile

## 6 cant
- [ ] "This PC can't be switched yet": how many things need changing; nothing was changed; Check again
- [ ] Each thing in the way in plain words with what to change and Show me how (TPM off; RAID / Intel RST)
- [ ] Make a Windows USB as the other way
- [ ] Tried on the owner's PCs
