#!/usr/bin/env bash
# "Update to Brackhorn" from Hearth OS, the part nobody touches (the owner's board 105): what Hearth OS left starts the setup's own screen from memory, it puts Brackhorn beside by
# itself and restarts into it, once; then Debian again with every file as it was.   99-update-itself.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
for p in systemd-ukify systemd-boot-efi "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm python3-virt-firmware; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
test_system; sys="$w/system.sqfs"; export MEM=$(($(stat -c %s "$sys") / 1048576 + 3400))
SYSTEM="$sys" HEARTH_REAL=1 "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.installer=1 console=ttyS0 hearth.test.shell=ttyS1 hearth.desktop=before'
"$here/step/step.sh" "$w/stick.img" "$sys" "$w/start.efi"; rm -f "${w:?}/stick.img"
"$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; cp /usr/share/OVMF/OVMF_VARS_4M.fd "$v"; move_steps
debian_starts deb0 "$pc" "$v"
l="$(sudo losetup -fP --show "$pc")"; mkdir -p "$w/at"; sudo mount -o subvolid=5 "${l}p3" "$w/at"; d="$w/at/root/ostree/deploy/default/var/lib/brackhorn-setup"; sudo mkdir -p "$d"; sudo cp "$w/start.efi" "$d/"; sudo cp "$sys" "$d/system.sqfs"; sudo umount "$w/at"; sudo losetup -d "$l"
V='mkdir -p /var; mount -o bind /m/ostree/deploy/default/var /var || exit 1'
steps ready < <(echo "$V; echo '{\"files\": [\"system.sqfs\"], \"kargs\": [\"console=ttyS0\", \"hearth.test.shell=ttyS1\", \"hearth.desktop=before\"]}' > /run/f; hearth-move ready /var/lib/brackhorn-setup < /run/f || exit 1; echo IS-READY; umount /var")
steps after < <(echo "$V; hearth-move asked; echo IS-ASKED; umount /var")
debian_starts ready "$pc" "$v" ready; has ready IS-READY
(cd "$w" && timeout 2400 python3 "$here/session/drive_step.py" pc.img pc.vars "$MEM") 2>&1 | tee "$w/by-itself.txt" || true
grep -q "^drive_step: everything worked" "$w/by-itself.txt" || { grep -a WRONG "$w/by-itself.txt" | cut -c1-700 | head -6; echo "FAILED: by itself"; exit 1; }
debian_starts after "$pc" "$v" after; has after '"ok":true'; has after '"state":"beside"'
echo "the setup started from memory with its own screen, put Brackhorn beside Hearth OS by itself and restarted into it once; Hearth OS after that, every file as it was"
