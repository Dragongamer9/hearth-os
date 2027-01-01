# `.brackhorn`: Brackhorn's own package (a design, not built)

The owner, Dec 26, 2026: he wants Brackhorn's own package type, like a `.deb` (AppImages are fine, but not the way he wants to go), and
to see pictures of its windows before anything is built. So this is only the file, the trust and the dependencies on paper. What it
stands on is built and tested: `hearth-extra` (`init/src/extras.rs`, `STORE.md`), which already puts a program beside the read-only
system, tries it, switches with one write, goes back, takes it off without a trace, and leaves off one that stops the PC.

**What it is for a person:** double-click a `.brackhorn` file or press Get, read who made it and what it may do, give the administrator's
password, and it's in the app menu for everyone on the PC. One press goes back. Nothing it does is hidden.

| | `.deb` | `.brackhorn` |
| --- | --- | --- |
| Where its files go | all over the system | a place of its own, read-only; the system is never touched |
| What it does while installing | its scripts, as root, whatever they say | nothing: it *says* what it brings, Brackhorn does it |
| Who made it | whoever's repository you added | a signature on the file itself |
| Half installed | can happen | can't: it's one write |
| Going back | not really | one press, for it and what came with it |
| A bad one | can stop the PC starting | is left off by the third start |

## The file

One file, read from the front, so who made it and what it wants is known before the big part is even downloaded:

```
"BRKHORN" 0x01            8 bytes: what this is, and the format's version
manifest length           4 bytes, little-endian; at most 1 MiB
manifest                  JSON, UTF-8
signatures                2 bytes: how many; each one: the key (32 bytes) and its Ed25519 signature (64 bytes)
zeros                     up to the next 4,096 bytes
files                     a squashfs, zstd
```

A signature is over `"brackhorn-package-1\0"` and the manifest's exact bytes; the manifest has the size and SHA-256 of the files. So one
signature vouches for all of it, and a signature made for something else can't be used here. The bytes that were signed are the bytes
that are read: nothing is written out again and compared.

The files are **not unpacked**. The squashfs is opened where it lies (as the system and its layers are: `layers.rs`), read-only, at
the place `hearth-extra` uses now (`/data/system/extras/<id>/<version>/files`). Nobody, not even an administrator by mistake, changes a
program after it was checked, and removing it is removing one file.

## The manifest

```json
{ "id": "fun.example.paint", "name": "Example Paint", "version": "2.1", "maker": "Example", "site": "https://…",
  "licence": "GPL-3.0-or-later", "about": "…", "for": {"os": ["scratch"], "cpu": "x86_64"},
  "files": {"size": 41231360, "sha256": "…"}, "installed": 120000000,
  "needs": [{"id": "fun.hearthos.qt", "version": "6.8"}],
  "commands": {"example-paint": "bin/paint"},
  "menu": {"example-paint.desktop": {"name": "Example Paint", "run": "example-paint %F", "icon": "share/icon.svg", "opens": ["image/png"]}},
  "services": {}, "user-services": {},
  "may": ["your files", "the internet"],
  "keeps": ["~/.config/example-paint"], "data": [],
  "check": ["example-paint", "--version"], "new": ["…"] }
```

`commands`, `menu`, `services`, `user-services`, `check` and `data` are what `extras.json` has under `put` today, read by the same code
with the same rules: a name that leads out of its folder, a command Brackhorn has already, a link out of the package, rights set on a file
(setuid): refused. A word Brackhorn doesn't know under `may` or in a service is refused too, not passed over: an older Brackhorn must
never install something while leaving out a warning.

**No scripts, at all.** What packages use them for is said instead, and Brackhorn does it:

| A `.deb`'s script | Here |
| --- | --- |
| makes an account for a service | `"account": true` in the service: Brackhorn makes one, and takes it away again |
| makes folders, sets rights | `data` (under `/var/lib/<id>`, kept when it's removed unless you say otherwise) |
| turns a service on | `services`, with `"start": true`; shown before installing |
| device rules | `devices`: a kind and numbers (USB maker and product), from which Brackhorn writes the rule. Never a keyboard or a mouse |
| opens the firewall | `ports`: shown, and off until you turn it on |
| caches of icons, file kinds, fonts, schemas | made by Brackhorn from what's installed |
| brings old settings up to date | not possible: the program does that itself when it starts, as the person |

**Services** run as an account of their own, see only their own data folder, and get nothing else unless it's listed (the graphics card,
the network, a folder). One that has to be root says why in a sentence, and that sentence is on the install window in red.

## Who made it

Three cases, and the window says which, in these words:

1. **From the Brackhorn Store.** The Store's list, signed with the owner's key as today, has the package's SHA-256. Nothing new to trust.
2. **From a maker Brackhorn knows.** The Store's list has a `makers` block: name, site, key. A file signed with that key shows the name
   with a tick, also when it came from the maker's own page or a USB stick.
3. **From somebody Brackhorn doesn't know.** Signed, but the name is only what the file says. The window says so, says what the
   package may do, and asks for the administrator's password. The key is kept with the id.

- **An unsigned file, or one that was changed, is never installed.** No "install anyway".
- **An id belongs to its first key.** A newer version signed by another key is refused, whatever its name, unless the old key signed the
  change (`"next-key"`) or the package is removed first. This is what stops a stolen name.
- **Taking a key back**: `revoked` in the Store's list (key, from when, why). What it signed after that isn't installed; what's on the PC
  is left off and said, never silently deleted.
- **The keys themselves**: the owner's stays his (no tool and no AI ever handles it). A maker makes their own with `brackhorn-pack key`.
- **Not older**: the Store never offers an older version, and a file that is older than what's installed asks first.

What a signature does *not* say is that a program is good. It says who to blame, and that nobody changed it on the way.

## Shared dependencies

A package may bring its own libraries inside, and small ones should. For big ones (Qt, GTK 4, Electron's Chromium, Python) there are
**library packages**: ordinary `.brackhorn` files with `"library": true`, no menu entry and no services.

- **What the system has is there for all** (glibc, Mesa, GTK 3, PipeWire...). Every program and library in a package is looked at before it's
  used (`elf.rs`, built): each library and version it asks for must be in it, in what it `needs`, or in the system. If not, it isn't
  installed, and the window says what's missing.
- **`needs` is an id and the oldest version that works.** `"6.8"` takes 6.8 to 6.x. A library's first number is a promise: 7 may break
  things, so it's another library to Brackhorn. Both can be there at once (`<id>@6`, `<id>@7`); two packages can never fight over one.
- **One copy each**, at `/run/hearth/extras/at/<id>@<first number>`. A program finds it by the path built into it (RUNPATH), or by an
  `env` line in the manifest. Nothing goes into the system's own library folder, so a bad library only reaches what asked for it.
- **They come along by themselves**, in the same all-or-nothing step, with their size in the total. From the Store's signed list only: a
  file on a stick that needs one says so, and says where it is.
- **A newer library is tried against everything that needs it** (each one's libraries looked up, each one's `check` run) before the switch. If
  one doesn't fit, the old copy stays and it's said.
- **One that nothing needs any more** goes with the next change, after 30 days.
- **No other kinds**: no "conflicts", "recommends", "provides", no versions with an upper end. They're what makes package tools need a solver,
  and end in "held broken packages". What's needed is a list anyone can follow with a finger.

## All or nothing, and back

1. Everything needed is downloaded and checked; the disk's room is checked first.
2. Each is opened beside what's there, looked at, and its `check` run as nobody.
3. **One write** says which version of everything is used (`state.json`, the old one beside it). Power gone before it: nothing happened.
   After it: all of it did.
4. Services that ran are started again with the new version. If one doesn't start, step 3 is undone by itself.

**One press back** undoes the last change as a whole: a program and the library that came with it go back together. Today `hearth-extra`
goes back one program at a time; for this, `state.json` keeps the last sets (which version of what), as the system's own updates do
(`layers.rs`, `Set`). The person's own files are never part of it, and the button says that a newer version may have changed them.

A system update leaves packages alone. They're looked at again on the new system before they're used, and one that can't run there is
left off with the reason, and comes back when it or the system is updated (built, tested).

## What it's not for

The kernel, drivers, Mesa, glibc, the start-up, the desktop: those are the system's own layers (`hearth-update`), which get their one try
at the next start. A package can't bring them, or replace any file of the system.

Hearth OS on Debian doesn't change. The format would work there too (it needs overlay, squashfs and a service manager, all of which
Debian has), but that's for later and only if he wants it.

## Making one

`brackhorn-pack FOLDER` (Rust, to be written): reads `FOLDER/brackhorn.json`, looks at every program as the installer will, packs, signs with the
maker's key, and says what the install window will say. The same folder gives the same bytes every time. A GitHub workflow does the same for
the projects that want it; the key is a secret its owner puts there himself.

## What's left to build, once he has seen pictures

- In `extras.rs`: reading the file, squashfs in place of an unpacked folder, `needs`, sets, keys, accounts and data folders for services. Today it only
  takes the makers' own archives, vouched for by the system's or the Store's list.
- `brackhorn-pack`, and the file kind (`application/vnd.brackhorn.package`) opening the install window.
- Real walls around a service: Brackhorn's service manager starts things as another account, but passes over systemd's sandbox lines.

## Pictures he should see first

1. The window a `.brackhorn` file opens: from the Store, from a maker Brackhorn knows, from somebody it doesn't, and one that's refused.
2. What it may do, in words, with the red line for one that needs to be root.
3. Getting it, with what comes along; done, with Open; what went wrong, with a way out.
4. In the Store's Library: one press back (what goes back with it), and removing with or without what it kept.
5. A library nobody uses any more, if that's shown at all.

## His to decide

- The name is decided: `.brackhorn`, for all his apps (Jan 1, 2027).
- Whether packages from makers Brackhorn doesn't know can be installed at all (case 3), or only after a switch in Settings.
- Whether a package can be put in for one person only, without the password. (This design says no: like a `.deb`, it's for everyone. Brackhorn's
  own apps already have a way in for one person.)
- Whether Brackhorn's own apps move to it, and when. They don't have to.
