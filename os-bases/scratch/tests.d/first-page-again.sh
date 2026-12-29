#!/usr/bin/env bash
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
sudo apt-get install -y -qq tesseract-ocr netpbm "linux-modules-extra-$(uname -r)" >/dev/null 2>&1; sudo modprobe vgem 2>/dev/null; sudo chmod 666 /dev/dri/* /dev/kvm 2>/dev/null
rm -f back.img; DATA_MIB=3072 "$here/disk.sh" "$out" back.img 'good=a' empty || exit 1
at=$((2048 * 512)); mcopy -n -i "back.img@@$at" ::/hearth/a/cmdline back.cmd
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1/' back.cmd | tr -d '\n' > back.new && mcopy -o -i "back.img@@$at" back.new ::/hearth/a/cmdline || exit 1
exec timeout 5400 python3 "$here/session/first_page_again.py" back.img /usr/share/OVMF/OVMF_VARS_4M.fd "$2" "$3"
