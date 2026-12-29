#!/bin/bash
# The virtual PC's only program (init=): the system's folders, the two screens' EDIDs, then the test in a real labwc.
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin HOME=/root XDG_RUNTIME_DIR=/run/user/0 LANG=C.UTF-8
mount -t proc proc /proc 2>/dev/null; mount -t sysfs sys /sys 2>/dev/null; mount -t devtmpfs dev /dev 2>/dev/null
mount -t tmpfs run /run 2>/dev/null; mkdir -p /dev/pts /dev/shm; mount -t devpts pts /dev/pts 2>/dev/null; mount -t tmpfs shm /dev/shm 2>/dev/null
mount -t debugfs dbg /sys/kernel/debug 2>/dev/null; mount -t tmpfs tmp /tmp; mkdir -p /tmp/.X11-unix; chmod 1777 /tmp /tmp/.X11-unix
mount -o remount,rw / 2>/dev/null
mkdir -p -m 700 $XDG_RUNTIME_DIR
exec > >(stdbuf -oL sed 's/^/HCI| /' > /dev/ttyS0) 2>&1
# a change of the graphics card made by hand (udevadm trigger) counts as a plug, as the kernel's own does
mkdir -p /run/udev/rules.d; echo 'SUBSYSTEM=="drm", ACTION=="change", ENV{HOTPLUG}="1"' > /run/udev/rules.d/99-ci.rules
/usr/lib/systemd/systemd-udevd --daemon; udevadm trigger --action=add; udevadm settle -t 60
modprobe virtio-gpu; modprobe uinput; modprobe evdev; sleep 2
echo "kernel $(uname -r) labwc $(labwc --version 2>&1 | head -1)"
bash /ci/test.sh
echo "ALL-DONE"; sync; sleep 2; echo o > /proc/sysrq-trigger; sleep 60
