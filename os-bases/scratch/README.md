# Hearth from scratch (test branch only)

The owner, Nov 29, 2026: "Let's do it, obviously would be on a test branch until it's been perfected."

A Hearth base built from source by us instead of on Debian, as Rust as it can be (the owner, Nov 29: "Let's just go
with that one, Pure Rust"): the Asterinas kernel (written in Rust, runs Linux programs), our own startup program
and Rust tools wherever good ones exist, the whole base shipped as one system image (swapped in whole by an
update, the one before kept so a bad one never stops a device starting), and apps on top through the Hearth Store
(Flatpak and AppImage). It lives only on the `test/from-scratch` branch and is never merged or released until the
owner says it's ready. Hearth OS stays on Debian until then.

## Steps

1. **Boots in a virtual machine on GitHub** (now): Asterinas 0.19.0 built in its own build container, `hearth-init`
   (Rust, the first program that runs), uutils (the basic commands in Rust), in a small startup image; QEMU boots it
   on GitHub and checks it says `HEARTH-BOOT-OK`. Workflow: `scratch-base.yml`.
2. **No C at all in Hearth's own programs**: today they use musl (C) underneath, like every Rust program on Linux;
   Eyra (Rust in place of the C library) takes it out.
3. A shell, users and sign-in (sudo-rs), networking, logs, a service manager in Rust.
4. Graphics: Mesa (Vulkan for AMD, Intel and Nvidia's NVK), Wayland, Mantel in Rust on top.
5. Sound (PipeWire), Bluetooth, controllers; gamescope and Steam: Game Mode.
6. The system image: installed to a disk, swapped whole on update, the last one kept; the installer.
7. A spare device (the owner's pick), then side by side with the Debian edition.

## What's Rust

The kernel (Asterinas), everything Hearth writes, and the Rust versions of standard parts where they're good:
uutils coreutils, sudo-rs. What can't be Rust yet: graphics drivers (Mesa), sound, and Steam (Valve's). Asterinas
doesn't drive real graphics cards yet, so games and the desktop on real hardware wait for it (or for us to help
it there); everything else is built and tested in virtual machines until then.
