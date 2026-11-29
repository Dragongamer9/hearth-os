# Hearth from scratch (test branch only)

The owner, Nov 29, 2026: "Let's do it, obviously would be on a test branch until it's been perfected."

A Hearth base built from source by us instead of on Debian: our own build of the Linux kernel, our own startup
program and Rust tools wherever good ones exist, the whole base shipped as one system image (swapped in whole by an
update, the one before kept so a bad one never stops a device starting), and apps on top through the Hearth Store
(Flatpak and AppImage). It lives only on the `test/from-scratch` branch and is never merged or released until the
owner says it's ready. Hearth OS stays on Debian until then.

## Steps

1. **Boots in a virtual machine on GitHub** (now): the kernel built from kernel.org's source, `hearth-init` (Rust,
   the first program that runs), uutils (the basic commands in Rust), in a small startup image; QEMU boots it on
   GitHub and checks it says `HEARTH-BOOT-OK`. Workflow: `scratch-base.yml`.
2. A shell, users and sign-in (sudo-rs), networking, logs, a service manager in Rust.
3. Graphics: Mesa (Vulkan for AMD, Intel and Nvidia's NVK), Wayland, Mantel in Rust on top.
4. Sound (PipeWire), Bluetooth, controllers; gamescope and Steam: Game Mode.
5. The system image: installed to a disk, swapped whole on update, the last one kept; the installer.
6. A spare device (the owner's pick), then side by side with the Debian edition.

## What's Rust

Everything Hearth writes, and the Rust versions of standard parts where they're good: uutils coreutils, sudo-rs.
The kernel, the graphics drivers, sound and Steam stay what they are (C and C++, or Valve's).
