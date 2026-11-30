# Hearth Windows Apps

A Hearth Store app (people Get it; never built in, red flag 15) that runs Windows programs as their own windows on
the desktop. Approved mockup: docs/mockups/windows-apps, checklist docs/mockups/checklists/windows-apps.md.

The owner, Nov 30, 2026: WinBoat's apps "run very sluggish"; apps on the regular desktop "without needing to use a
browser or screen share"; the graphics card shared, not handed off ("windows and linux both use it"); "Needs to work on
Nvidia, AMD and Intel Intigrated and Graphics cards"; "We are gonna test them, and we will improve them if we have
probems".

## How it runs a program

1. **Wine and Proton first.** No VM, no streaming: the program runs on the PC and its card at full speed. Most
   programs stop here. This is Hearth's own Windows apps (docs/WINDOWS-APPS.md: a prefix per app, the Proton
   detector, Try with the next Proton, logs), which the app uses rather than repeats.
2. **The hidden Windows** for what Wine can't run: real Windows 11 in QEMU/KVM, started only when one of its apps is
   opened and put to sleep after. Its apps open as their own windows on the desktop through RDP RemoteApp (FreeRDP 3,
   AVC444 encoded and decoded by the card, on 127.0.0.1 only).

## Sharing the graphics card (virtio-gpu Venus)

WinBoat is sluggish because its Windows has no graphics card: the processor draws everything. A card can't be handed
to Windows (passthrough) without taking it from the desktop, and most Hearth PCs have one (the RTX 5070 PC's
i7-14700F has no built-in graphics; the handhelds have one chip). So the card is shared:

- QEMU's `virtio-vga-gl` with `blob=true,hostmem=4G,venus=true` and `-display egl-headless,rendernode=…`, the guest's
  memory shared (`memory-backend-memfd,share=on`).
- virglrenderer's render server runs the guest's Vulkan on the host's own Vulkan driver: Nvidia's (RTX 20 and newer),
  RADV (AMD cards and built-in Radeon), ANV (Intel Arc, Iris Xe, UHD). It needs VK_EXT_external_memory_dma_buf,
  VK_EXT_image_drm_format_modifier and VK_KHR_external_memory_fd.
- Inside Windows, a WDDM driver and Mesa's Venus Vulkan driver; DirectX 9 to 12 become Vulkan through DXVK and
  vkd3d-proton (as Proton does), OpenGL through Zink.

Guest drivers doing this today (Nov 2026; all early, test-signed so test signing is on inside the hidden Windows only):
vgpu3d (fastchain/vgpu3d; tested on an RTX 4090 with Nvidia's driver, unpatched QEMU 9.2+ and virglrenderer 1.0+ with
Venus), vmlab-win3d (VMLabDev, MIT; AMD, Intel and an RTX 5090 with a patched QEMU and virglrenderer), Conduit
(sr-tream), and viogpu-wddm (virtio-win PR 943) toward the official virtio-win drivers. The first test uses vgpu3d;
the others are tried where it has problems.

## The test (before the app)

`hosts/linux/windows-apps/hearth-windows-test` on the owner's PC: `check`, `setup WIN11.iso`, `start`,
`app 'C:\…\app.exe'`, `stop`, `report`. Everything stays in ~/Hearth/Windows-test; nothing touches booting, the
desktop's graphics or Hearth's settings. `.github/workflows/windows-apps-parts.yml` checks what Debian trixie's QEMU
and virglrenderer have and builds virglrenderer with Venus and its render server as a part when they haven't.

What the test must show on each kind of card before the app is built: `vulkaninfo --summary` in Windows names
"Virtio-GPU Venus" and the real card; a 3D program (Fusion 360) smooth as its own window on the desktop; the desktop
itself unaffected while it runs; Windows asleep gives its memory back.

## How it ships

A new Store app in quick-update.yml (main and test), its parts fetched by SHA-256 into its own folder. QEMU, FreeRDP
and the render server come from Debian's packages through hearth-admin with the admin password once (red flag 14),
or from its own part when Debian's lack Venus. Nothing in it can stop the PC from starting or Game Mode from coming up.
Its version follows the owner's MAJOR.SMALL.N scheme (1.18.1 for its first) with his go-ahead.
