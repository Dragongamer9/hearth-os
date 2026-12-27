#!/usr/bin/env bash
# The stick's start menu (docs/mockups/move-from-debian/1-start-menu.png): every line of it, in its order, with a PC that has Windows; each picked with
# the arrows starts what it says, Down once is still "Try", and left alone it installs. With a picture of the one that repairs.   88-start-menu.sh OUT
. "$(dirname "$0")/../install/vm.sh"
sudo apt-get install -y -qq netpbm tesseract-ocr dosfstools mtools >/dev/null; little_system
SYSTEM="$w/little.sqfs" HEARTH_REAL=1 DATA_MIB=1024 "$here/disk.sh" "$out" "$w/menu-stick.img" 'good=a' empty 'console=ttyS0'
cd "$w"; truncate -s 100M mesp; mkfs.vfat -F 32 -n WINESP mesp >/dev/null; mmd -i mesp ::/EFI ::/EFI/Microsoft ::/EFI/Microsoft/Boot; head -c 200000 /dev/urandom > mf; mcopy -i mesp mf ::/EFI/Microsoft/Boot/bootmgfw.efi
truncate -s 200M menu-nvme.img; printf 'label: gpt\nstart=2048, size=204800, type=C12A7328-F81F-11D2-BA4B-00A0C93EC93B\n' | sfdisk -q menu-nvme.img; dd if=mesp of=menu-nvme.img bs=1M seek=1 conv=notrunc status=none
for d in menu-sata outside hearth; do truncate -s 100M $d.img; echo 'label: gpt' | sfdisk -q $d.img; done
cp /usr/share/OVMF/OVMF_VARS_4M.fd menu.fd
timeout 1500 python3 "$here/session/own_drives.py" menu menu-stick.img menu-nvme.img menu-sata.img menu.fd 2>&1 | tee menu.txt || true
grep -q WRONG menu.txt && { echo "FAILED: the start menu"; exit 1; }
[ -s hearth-scratch-start-menu.png ] || { echo "FAILED: there's no picture of it"; exit 1; }
rm -f menu-*.img mesp mf outside.img hearth.img; echo "the start menu: every line in its order, each starts what it says; $(grep -c ' ok ' menu.txt) things looked at"
