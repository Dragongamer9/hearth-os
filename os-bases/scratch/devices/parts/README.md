# What's in the PCs Hearth from scratch must run on

One file a PC, one part a line: `modalias | what it is | where that's known from`. `../coverage.py` holds each against the
drivers this kernel has (tests.d/61-parts-covered.sh) and says which has none. A line starting with `?` is a part the PC may
have instead of another (which one isn't known): it's said when it has no driver, and doesn't fail the test.

"log" means seen in a log the owner sent (the private hearth-logs), "model" means known for the model or its chipset, not seen.
Hearth from scratch writes a PC's real list itself at every start: /run/log/parts.txt, every part's modalias.

## What to look at on each PC's first start (read from the code and the logs, Dec 26, 2026; none of it tried on the real PCs)

| PC | What's ready | What to look at |
| --- | --- | --- |
| ROG Xbox Ally | every sure part has a driver; Handheld Daemon 4.1.12 knows this model; the power limits it uses are named in `kernel.config` | the special buttons do nothing from the USB stick (the daemon stays off there on purpose), only once installed; which microSD reader it has isn't known |
| Legion Go S | every sure part has a driver; Linux's own driver for the pad leaves the daemon its way in | the power limits go through Linux's own drivers now (`../handheld-lenovo-linux.patch`), tried on made-up files only; no fan curve, power light or 80 % limit that way; its firmware says errors of its own when the mode changes (on Debian too) |
| Laptop (IdeaPad Slim 3) | graphics, sound, touchpad | Wi-Fi: the log says Realtek's rtw89 driver, not which chip; 8 GB of memory |
| Dad's PC | by its models only: there's no log of it | a parts log first; the G15's extra keys; it was never read which board and Wi-Fi it has |
| HP Chromebook (Bloog) | the charger: the fault is in Linux 7.3.4 and mended in 7.3.5, and 7.3.11's `cros_usbpd_notify.c` is 7.3.5's to the letter; speakers and microphone: the driver, its firmware, wiring and profiles for both headphone chips; the touchscreen is asked again, one at a time (`init/src/touch.rs`) | that his freeze was this fault is very likely, not proven: no log caught it; sound, microphone and touchscreen on the real one |
