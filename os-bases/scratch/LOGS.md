# The one log

The owner, Dec 29, 2026: "on Hearth from scratch i want EVERYTHING logged so we can find it in the logs when reported".

Everything that happens is a line in one log, in one form:

    2026-12-29 17:40:03.123 -0600 | 12.345 | ERROR | brackhorn-sys[150] | the USB device 2-3: block (asked by usbguard) | not done: … | 120 ms

when, seconds since the start, how serious (info, warn, ERROR, CRASH), which part and its process (`/1000`: the account, when it isn't
root), what, how it ended, how long it took. `log/` is the shared part (Rust); `hearth-log` the program, `brackhorn-log` as well.
Our programs are called brackhorn-… in it (`names.list`); `show` and journalctl find them by their old name too, and lines from before by the new one.

## How it works

- **Handing in** (`log/src/send.rs`): a program's line goes to `/run/hearth/log/in` and nobody waits. When it can't be taken at once it goes to
  a small file in memory (512 KB an account), which the keeper puts in the log as soon as it can.
  One gap is known: a line handed over in the very moment the keeper is killed (a crash of it) goes with it. Lines said once it's gone are kept.
- **The keeper** (`hearth-log keep`, the service `syslog`): writes the log. It also takes what other programs send to the system's log
  (`/dev/log`) and what every service prints (`/run/log/*.log`, the kernel's words too).
- **Where**: `/data/system/log/hearth/00012-003.log`: start 12, its third piece. Finished pieces are packed. Administrators and root can read it.
- **Room**: 64 MB for all of it, less on a drive that's nearly full (an eighth of what's free); the oldest pieces go first, so many more
  starts than five are kept. The services' own output files of the last five starts get 64 MB together too.
- **After a crash or a power cut**: an error is put on the drive at once (once a second at most), everything else within five seconds.
  hearth-init puts in the last lines itself while turning off.
- **A full or read-only drive**: the newest lines (1 MB) wait in memory and are put in when it can be written again.
- **While somebody is signed in** hearth-session, which is theirs, follows what their own services, their session and Mantel print
  (`log/src/follow.rs`: `~/.local/state/hearth/log`, `~/.local/share/nimbus`, `/run/user/N/nimbus-shell.log`) and hands it in, held back where it
  shouts. Nothing of the system's reads in anybody's folder.
- **Mantel and the sign-in page** can't hand in by themselves (QML): they print `HEARTH-LOG {"w": what, "e": how it ended, "l": "warn", "d": ms}`,
  and whoever follows their output makes it a line like any other. In Mantel that's `HearthLog.qml` (what to say: `hearth-log.js`): notices word for word,
  rows, buttons, switches and choices of Hearth's pages, settings old and new, helpers by their word with how they ended, the app menu, the power menu,
  the lock, permissions; `LogWatch.qml`: screens, sound, network, Bluetooth as they change. A row on a page about networks, devices or people is "a row".
- **Hearth's apps** (`hosts/hearth-apptheme/onelog.rs`, in both families through what they share): started, ended, broke and where; what was pressed,
  by the words on it; what the app asked a helper or its own back and how that ended; messages in the color for what's wrong; settings saved,
  old and new. The Rust ones do it through hosts/hearth-ui (`said.rs` round each window, `run.rs`, `settings_file.rs`), the web ones through
  `apptheme.rs` and `onelog.js`. Hearth's own Game Mode (hosts/hearth-rs) and Trivet don't have it yet: only what they print.
- **The Python helpers** (`log/python/hearth_log.py`): Python loads it at every start and it leaves at once unless the program is Hearth's. What
  broke one and where, how it ended when that wasn't well, those that stay starting and ending, those that took over 8 seconds, settings saved. One that
  went well says nothing: Mantel and the apps say what they asked for.
- **What changes the PC** (`init/src/did.rs`): the installer, updates, the move, Recovery and the Store's parts say what they were asked, each step as it
  begins, and how it ended, with the error a person sees. The home server's and the Store's Python helpers say what they did when it went well too.
- **Games**: Steam's own record of each game's programs (`gameprocess_log.txt`) becomes "Steam game 570 starts" and "ends", with its exit code; games
  Hearth starts itself are in `bridge.log` (started, ended, how each program ended), which is followed too.
- **Whose words**: apps and helpers keep a text only as far as it stands in the app or the helper itself, or is one of the system's error words.
  The rest is "[…]": `The printer […] is out of paper`. A button whose words aren't Hearth's is "something".
- **Hardware as found** (`init/src/found.rs`) 15 seconds after the start: the PC, processor, memory, graphics, sound, network, drives, battery; a part no
  driver looks after is a warning. What comes is the kernel's own line; an input device that goes is hearth-devices'.
- **Who shouts** is held back: 300 lines at once, ten a second after that; errors have a measure of their own. What another program says over
  and over is written once, and counted every ten minutes. What was left out is said with its number.
- **At rest** the keeper does nothing: no timer, no write.

## What's never written

`log/src/clean.rs` is the one cleaner, and every line goes through it: passwords, codes, keys, tokens, web addresses, e-mail addresses, Steam
numbers, names of networks and Bluetooth things, whose phone or headset it is, hardware and internet addresses. Your own files only as folder and kind
(`~/Documents/….odt`). Its test is a list of such things: add to it whatever turns up. Hearth's own programs never hand in what was
typed, the clipboard, what's in files or messages in the first place. Of another app's notification only whose it was is written.

The services' own output files (`/run/log/*.log`) are kept as the programs wrote them, as before this log; Send logs cleans everything it sends once more with this cleaner.

## Nothing is written while nothing changes

A signed-in PC nobody touches writes about 6 KB a minute (it was 2,500: the file index was in its own index and wrote itself again for ever, and small
files were written every minute). `tests.d/33-session-at-rest.sh` measures it, program by program and file by file, and fails over 100 KB.

## Finding it

- `hearth-log show [PART] [--wrong] [-n LINES]`
- Send logs, the stick's file and Hearth Recovery put first: what went wrong (newest first), the last ten minutes, what may be wrong, then
  everything. A time in what the person wrote ("froze at 9:30 pm", "10 minutes ago") puts the minutes around it before all that.
- What's sent is 600 KB at most (the bug-report service's limit), the oldest lines left out first; `hearth-send-logs --save` is that same report, whole.

## Steps

- [x] 1. The shared log, hearth-init and the services, hearth-sys (what was asked, by which program, how it ended, settings old and new),
  crashes, Send logs, the stick and Recovery's Send logs.
- [x] 2. `journalctl` (hearth-ctl) reads this log with times and starts, so the Logs app does without a new look.
- [x] 3. Sign-in, the session and Mantel; what the person's own services print; sleep and waking; hardware as found and as it comes, goes or fails.
- [x] 4. The Rust apps through hosts/hearth-ui, the web apps through hosts/hearth-apptheme, Hearth's Python helpers through one shared module: start,
  end, crash, each action by its name, each error shown, each setting old and new.
- [x] 5. The installer, updates, moving, Recovery, the Store's parts, the home server's helpers, games started and ended.
- [ ] 6. Slow things and missed answers.

For the owner's okay first: a field for the time of the fault on the Send logs page (until then a time in the words works), and any new look for Logs.
