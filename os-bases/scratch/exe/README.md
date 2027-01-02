# brackhorn-exe: our own way to run Windows programs

A Windows program is the same machine code a Linux one is. What it needs besides is a loader for its file format, and the functions it
asks Windows for. Both are here, in Rust, written from Microsoft's public documentation (the PE format, the x64 calling convention, and each
function's page). No Windows files, no leaked Windows code, and no code of Wine's.

Where facts come from besides: Vulkan's and OpenGL's lists are Khronos' (vk.xml, Apache-2.0 OR MIT; gl.xml, Apache-2.0). DXGI's and Direct3D 10's ids
and the order of their functions are as in Microsoft's windows crate (MIT OR Apache-2.0). `D3D10CoreCreateDevice` is on no page of Microsoft's: what it
takes is from DXVK's source (src/d3d10/d3d10_core.cpp, Copyright (c) 2017 Philip Rebohle, 2019 Joshua Ashton, 2019 Robin Kertels, 2023 Jeffrey
Ellison, zlib license).

- `pe.rs`: reads an .exe or .dll, puts it in memory, fixes its addresses, and connects each function it asks for to ours.
- `run.rs`: what a program finds around it when it starts (its thread's block, its process's), threads, and how it ends.
- `path.rs`: C:\, D:\ and Z:\. Your own folder is the real one; Program Files, Windows and AppData are the program's own, in its space.
- `old/`: 32 bit programs (below). `com.rs`: COM's objects, and how to make one (its first lines say how). `ole.rs`: oleaut32's texts, values and lists.
- `sound/`: WASAPI, waveOut, DirectSound and XAudio2, all through PulseAudio's library when it's there. `pad/`: controllers, for XInput and DirectInput.
- `others/`: how finished parts of others are built, unchanged, each with its license: FAudio (XAudio2's mixing).
- `vulkan.rs`, `opengl.rs`: vulkan-1.dll and opengl32.dll, handed to Linux' own with each call turned around. Their lists of functions (`calls.rs`) are
  made by `tools/vulkan.py` and `tools/opengl.py` from Khronos' own (Apache-2.0 OR MIT, Apache-2.0). `screens.rs`: monitors and display modes.
  `games.rs`: small things Direct3D's .dlls ask for.
- `k32.rs` and the files beside it: kernel32. `crt.rs`: the C library most programs use (msvcrt and the newer ucrt).

- `registry.rs`: the registry, as .reg text in the program's space (`registry/user.reg` the person's part, `registry/machine.reg` the rest).
- `system.rs`, `later.rs`, `access.rs`, `net.rs`, `console.rs`: other programs, timers and drives; reads that go on, pipes with a name and watched folders; who you
  are; the network; the terminal. `fds.rs`, `crt_more.rs`: the C library's numbers for files, and the rest of it. `cpp.rs`: C++ errors. `last.rs`: what
  a text program wants of the .dlls for windows, used only while nothing else has it.
- `cmd/`: the command prompt, our own: .bat and .cmd files, `cmd /c …`, and the C library's `system`. Where Windows has cmd.exe a small file stands for it. What it can: everything
  of the language (set, if, for, call, goto, setlocal, pipes, files in place of the screen) and copy, move, del, ren, md, rd, type, dir, mklink, start and the small ones. Beside it, each standing in System32 the
  same way, are programs of our own for findstr, find, where, xcopy, timeout, reg, tasklist, taskkill, sort, more, attrib, choice and robocopy. The others that come with Windows (powershell, schtasks, icacls…) aren't here yet, and it says so by name.
  `rd /s` and `del *` refuse a whole drive and your own folder.
- `secure/`: HTTPS by Windows' own functions. `sspi.rs` is schannel, `certs.rs` crypt32, `winhttp.rs` and `wininet.rs` those two and urlmon's downloads, on `http.rs`. The secret part is rustls (Apache-2.0
  OR ISC OR MIT) with ring, the check of certificates rustls-webpki (ISC), against the system's own list (`/etc/ssl/certs/ca-certificates.crt`; SSL_CERT_FILE names another). One that isn't in order is refused; what a program says it
  overlooks is only that one thing. Lists of certificates taken back are looked at when a program asks for it. TLS 1.2 and 1.3, HTTP/1.1. Not here: showing a certificate of your own, serving, NTLM and Kerberos, HTTP/2, ftp.
  `afd.rs`: waiting for many sockets, as programs made with tokio or libuv ask for it (how, from mio, MIT).
- `secure/keep.rs`: CryptProtectData, for passwords and keys a program keeps in a file. They're encrypted with a key of the program space's own (`keys/yours`, AES-256-GCM), which only your account may read.
  **It helps against** other people with an account on the PC, and somebody who gets hold of only the program's file (one that was copied, sent or put in a cloud), and a change to what's kept is noticed.
  **It doesn't help against** anything that runs as you, another program included: it can read the key as well. Nor against whoever has the PC's admin password, or the whole folder or disk with the key in it, a backup
  too, unless the disk itself is encrypted. On Windows the key also hangs on your password; here it doesn't. What one program space keeps can't be opened in another, and without `keys/yours` it can't be opened at all: a key file
  that's damaged is left as it is and never made anew. A program that wants the person asked each time is told that isn't here.
- `halt.rs`: SuspendThread, GetThreadContext and SetThreadContext, which programs made with Go, Mono or a collector of their own need. A thread is only stopped in the program's own code, or where it waits for something
  and holds nothing: in the middle of our code it could hold a lock that everybody else needs. Its registers can be looked at anywhere, but while it's in our code they're ours, and it can't be sent elsewhere then
  (that's refused). Stopping where memory is touched (the processor's own traps) isn't here.
- `trace.rs`: with `BRACKHORN_EXE_TRACE=1` each of our functions a 64 bit program calls is written down with what it's given: the quickest way to find what
  goes wrong. `=count` only counts them, `=map` tells `perf` what's where. `BRACKHORN_EXE_LOG=1` says what couldn't be opened, and the registers when it stops. `BRACKHORN_DLLS` is a folder with others' finished .dlls.

    brackhorn-exe PROGRAM.exe ARGS…        runs it
    brackhorn-exe --can PROGRAM.exe        says what it asks for that isn't here yet (ends with 3 when something is missing)

## It has to feel like the program was made for Brackhorn (the owner, Jan 1, 2027)

- Its windows are real windows of the desktop: the desktop's title bar, snapping, all windows, the right size on every screen, sharp text.
- It's an app like any other: in Start, on the bar with its own icon, found by search, taken off in Settings.
- Open and save use the desktop's own file window, with C:\ and D:\ as in Files. So do notifications, copying, dragging files in and out, printing,
  and light or dark.
- Double-clicking a file opens it in the program that made it, when that's the one picked.
- Nobody sees how it's done: no prefixes, no settings to get right, no extra window while it starts.

What isn't here yet isn't pretended: a program that asks for it is told so by name, and Brackhorn opens that one another way.

Order: programs that only print text (now), windows and menus, installers, sound and pictures, games.

## Pictures for games

Direct3D 8 to 11 is DXVK's finished .dlls (zlib license), Direct3D 12 vkd3d-proton's (LGPL-2.1): unchanged, in the folder `BRACKHORN_DLLS` names, never
in the repo. They run on our core like a program's own .dll and draw through our vulkan-1.dll. `tests/graphics` draws the same triangle with Vulkan,
OpenGL and Direct3D 8 to 12, in 64 and in 32 bit, reads it back and checks it; the pictures go to the branch hearth/exe-graphics-out. `d3d10.rs` is the
front door of Direct3D 10 (making a device), which DXVK leaves to others; effects and making shaders of their text aren't there.

**In 32 bit** nearly every structure of Vulkan's is another size, because of the addresses in it. `vulkan/narrow.rs` lists each one's two layouts and what
each function takes, made from Khronos' list by `tools/vulkan.py` too; `vulkan/small.rs` writes them over by it, on the way in and back. The tests hold the
list against Khronos' own header, for both kinds of compiler. OpenGL needs that only for a few lists of addresses. Not offered in 32 bit: video decoding and
encoding, and VK_EXT_debug_report (VK_EXT_debug_utils is there).
*The card's memory* has to be where the program reaches it. Mostly it is by itself, since nothing above is free. When a driver puts it further up all the
same, it's told where (VK_EXT_map_memory_placed); one that can't be told gives the program VK_ERROR_MEMORY_MAP_FAILED, and it's said in words: a game then
most likely won't start. All of a program's memory and what it sees of the card's share its 2 or 4 GB, as on Windows.

**A window.** Until somebody says what Wayland knows it by, what's drawn for it is seen by nobody. Four small functions say it, all giving `None` now:
`surface_of` and `size_of_window` (vulkan.rs), `desktop` and `window_of` (opengl.rs). They want libwayland's own pointers (wl_display, wl_surface), which
wayland-client only has with its `system` feature. What comes after them for Wayland is written but hasn't been tried yet.

## Where the facts come from

What a program has to find (each interface's id, the order of its functions, where things are in a struct, the numbers) is a fact about Windows. Such facts are taken
only from Microsoft's own words and from sources under a free license, and never from Wine's or mingw's files:

- **Sound, controllers and COM** (`com.rs`, `ole.rs`, `sound/`, `pad/`): `src/facts.rs`, written by `tools/windows.py` from Microsoft's `windows` crate 0.101.0 (MIT OR
  Apache-2.0), which Microsoft makes from its metadata of Windows. Two tests in `com.rs` hold every list of functions we give a program, and every struct we read by hand,
  against it, for 64 and 32 bit. What each function does: its page on learn.microsoft.com.
- What that crate doesn't have: the seven errors of DirectSound and the numbers of DirectInput's properties, from Microsoft's own dsound.h and dinput.h (only the numbers:
  those files are under the Windows SDK's license, and nothing of them is here). XAudio2 2.7: SharpDX (MIT). Functions asked for by number: oleaut32 from pefile (MIT), dsound
  from DirectX-Wrappers (zlib), XInput's 100 and 108 from SDL (zlib), and xinput1_3's 2 to 8 from the list of exports of
  nefarius' DsHidMini (BSD-3-Clause, `XInputBridge/XInput.def`), which stands in for that .dll. Microsoft's own .dlls aren't opened for this: their license only speaks of installing and using them, and forbids taking them apart.
- **Files, other programs, the network, the terminal, who you are, the registry**: their error numbers, constants and structs are in `src/facts.rs` too; the test in `laid_out.rs`
  holds every place we write by hand against it.
- **What no list of Microsoft's has**, and so isn't checked by a test against one: most of a process' own block (RTL_USER_PROCESS_PARAMETERS: the metadata only names the
  program's path and its line; where the standard files and the flags are is general knowledge); the tables behind C++ errors (`cpp.rs`: FuncInfo, ThrowInfo and the
  names of types), from LLVM's sources (Apache-2.0 with LLVM exception), which write the same tables, and Microsoft's post "Making C++ Exception Handling Smaller on x64"; and what the C library keeps to itself (FILE, lconv, its
  names of days and months). Real programs made by Microsoft's compilers, clang and mingw's run in the tests, which is what shows these are right. None of it is from Wine, ReactOS or mingw's headers.
- **Vulkan and OpenGL**: Khronos' own lists (above).

A new fact goes into the lists at the top of `tools/windows.py`, and the file is made again.

## Installers

Three kinds are really run by the tests (tests/windows/use.py): 7-Zip's own, one made with Inno Setup (PuTTY's of 2016) and one made with NSIS (NSIS' own). Each
installs, what it installed is used, and it's taken off again. On the desktop itself (tests/windows/lumen.py) they're opened with brackhorn-programs, as a double
click does, and what they put in their Start menu is opened from the desktop's Start.

- An installer writes shortcuts (.lnk) into the program's own Start menu, and nothing else: brackhorn-programs reads them when it's done and makes the desktop's
  entries, which open through it. So one whose program can't run here yet isn't a dead end: it finds another way, or says what's missing.
- One that asks for an administrator is told that it is one (src/access.rs): all of its C: and its registry are its own. Over the PC it gets nothing by it.
- A kind of window that isn't here is said by name, like a function; and a program that ends because of it, before anything was seen, ends with 120.
- Programs in the same space can leave messages for each other's windows (src/user/peers.rs): an uninstaller's two halves do. Only numbers, no addresses and no
  texts (WM_COPYDATA), and FindWindow doesn't look in other programs yet.
- Formatted text (Rich Edit) is shown without its looks. Files that are deleted go into the desktop's Trash when a program asks for that.

### Installers made of tables (.msi)

An .msi has no program in it: it's a database that says which files go where, and Windows' own msiexec carries it out. `src/msi/` is ours: `brackhorn-exe x.msi`, or
`msiexec /i x.msi` from a program or the command prompt. It's from Microsoft's pages on Windows Installer; the numbers programs ask msi.dll's functions by are the order of
the names on Microsoft's own list, held against what real installers' .dlls ask for.

- `db.rs` reads the tables (and answers the SQL that installers' .dlls ask), `cab.rs` unpacks the files, `says.rs` knows texts with [names] in them and conditions.
- `steps.rs`: each standard step says what's to be done; `work.rs` does it, and can undo all of it: when something goes wrong, or is called off, everything is as it was,
  an older version that was to be replaced included.
- `own.rs`, `api.rs`: steps of the maker's own. A .dll's function runs in a process of its own, 32 or 64 bit as it is.
- `ask.rs`: one page of ours with the licence, instead of the maker's pages; then how far it is. So folders and parts can't be picked with the mouse; on a line they can
  (INSTALLDIR=…, ADDLOCAL=…).
- What can't be done is said by name, and then nothing is left behind: scripts (VBScript, JScript), files spread over several cabinets, patches (.msp), changes to a package
  (.mst), .NET's shared parts and ODBC. Windows' services are put down but don't run: the person is told at the end.
- Tests: `tests/msi/`. `make.py` makes an installer that uses what makers use, `run.py` puts it in, lets it go wrong and takes it off, and compares real ones file by
  file with what msiextract finds in them.

## 32 bit programs

Most installers and many older programs are 32 bit. Brackhorn has no 32 bit Linux libraries and needs none: a 64 bit process may run 32 bit code, by a far
jump to another code segment (0x23, and 0x33 back), which Linux always has. So it's one process, with our functions in 64 bit and the program in 32.

**Memory.** Everything the program gets to see must be below 4 GB (below 2 GB, unless the program says it can use more). Before anything else,
`old::begin` takes all free addresses above that, with nothing behind them, and uses up what the C library has left there. From then on every piece of memory
(stacks, malloc, mmap, Rust's own, whatever a library asks for) is low, because there's nowhere else: nobody has to think of it. An address that is high all
the same (something inside our own program or Linux' libraries) is noticed when a function gives it back, and said by the function's name.

**Registers.** At each switch `fs` changes: Linux keeps each thread's own things there in 64 bit, Windows its thread block in 32 bit. Only where it points
changes, which the processor does itself (`wrfsbase`: PCs since about 2012, Linux since 5.9), not what's in it. `gs` always points at the 64 bit thread
block, and is set again on each way in, in case the program changed it. `ds`, `es`, `fs`, `gs` get 0x2b once per thread. The stack is the same one for both.
Signals wait for the first thread, which never runs the program's code; an error of the processor's goes through `bh_crash`, which sets `fs` right first.

**The program calls us.** Each function it asks for is, the general way, ten bytes of 32 bit code: a number, and on to the one place that switches. There `go` takes the
arguments off the 32 bit stack by what the function's types say (`win!` also writes those down: `sig`), and calls the same function 64 bit programs get:
- up to 4 bytes, `usize` and addresses: 4 bytes; `u64`, `i64` and `f64`: 8. `Handle` and `isize` keep their sign, so -1 stays -1.
- `*mut usize`, `*mut Handle`, `*mut *mut T` (where an address goes): ours writes 8 bytes, so it gets a place of its own and 4 are passed on.
- `Back`, and `extern "win64" fn`: a function of the program's. It's made one that any code of ours can call. **Write `Back`, not `usize`, for those.**
- `*const Handle`, `*const usize`, and a name it doesn't know: it can't tell, so that function isn't there until it has its own version.

A struct that differs can't be seen in the types. So a function with one gets its own version in `old/`, which goes first. **If you write a new function that
takes a struct with an address or a handle in it, it needs a line in `old/` too.**

**Windows** (`old/user.rs`). `old/shapes.rs` has both forms of each struct and says which message and which notice carries which; `tools/shapes.py` makes it
from Microsoft's own `windows` crate. A function with such a struct is a line in `TAKE`. A message on its way to a window procedure of the program's gets its
struct in the short form, one from the program in the long form, and afterwards what was changed is changed in the other. A struct that's under way is known
in both forms: passed on, it's the same one. A procedure of ours that a program gets (GetWindowLong, GetClassInfo) is a piece of 32 bit code it can call.
A new message with a struct: a line in `MESSAGES` or `NOTICES` in `tools/shapes.py`.

**The short ways** (`old/quick.rs`). When everything a function takes and gives is plain (numbers, addresses, 8 bytes, numbers with a point), its code is
written the first time it's asked for and does only that. Around a dozen that are called all the time (the last error, TLS, a lock nobody waits for,
Interlocked…, `_ftol`) never leave 32 bit. What's left of a call is mostly the processor's: two far jumps and two `wrfsbase`. CI says what each part costs.

**We call the program** (`back`, `call`): the other way round. However many bytes it takes off the stack, the way home is found again, so nobody has to know.
**Errors** are a list on the stack that begins at fs:[0] (`old/seh.rs`), also for `__try` and for C++ made by Microsoft's compilers (`old/cpp.rs`).

What can stand in the way: a processor or Linux without `wrfsbase`, a system that forbids memory that's written and run, a limit on addresses
(`ulimit -v`). Each is said in words. A program that puts something in `fs` itself (`mov fs, ax`) loses its thread block: no ordinary one does.
