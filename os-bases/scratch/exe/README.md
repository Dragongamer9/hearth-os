# brackhorn-exe: our own way to run Windows programs

A Windows program is the same machine code a Linux one is. What it needs besides is a loader for its file format, and the functions it
asks Windows for. Both are here, in Rust, written from Microsoft's public documentation (the PE format, the x64 calling convention, and each
function's page). No Windows files, no leaked Windows code, and no code of Wine's.

- `pe.rs`: reads an .exe or .dll, puts it in memory, fixes its addresses, and connects each function it asks for to ours.
- `run.rs`: what a program finds around it when it starts (its thread's block, its process's), threads, and how it ends.
- `path.rs`: C:\, D:\ and Z:\. Your own folder is the real one; Program Files, Windows and AppData are the program's own, in its space.
- `k32.rs` and the files beside it: kernel32. `crt.rs`: the C library most programs use (msvcrt and the newer ucrt).

    brackhorn-exe PROGRAM.exe ARGS…        runs it
    brackhorn-exe --can PROGRAM.exe        says what it asks for that isn't here yet (ends with 3 when something is missing)

What isn't here yet isn't pretended: a program that asks for it is told so by name, and Brackhorn opens that one another way.

Order: programs that only print text (now), windows and menus, installers, sound and pictures, games.
