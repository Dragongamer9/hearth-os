#!/usr/bin/env bash
# The USB stick in a virtual PC: it starts, the installer is on the screen, and Hearth is installed onto an empty drive by using the
# installer itself with a keyboard; then that drive starts, to the sign-in.   72-install-screens.sh OUT
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"
sudo apt-get install -y -qq tesseract-ocr >/dev/null 2>&1; sudo chmod 666 /dev/dri/* 2>/dev/null
rm -f screens-stick.img screens-drive.img
HEARTH_REAL=1 "$here/disk.sh" "$out" screens-stick.img 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1' || exit 1
truncate -s 80G screens-drive.img; cp /usr/share/OVMF/OVMF_VARS_4M.fd screens.vars
fail=0
timeout 2400 python3 "$here/session/drive_install.py" screens-stick.img screens-drive.img screens.vars 2>&1 | tee -a session-said.log; [ "${PIPESTATUS[0]}" = 0 ] || fail=1
rm -f screens-stick.img screens-drive.img screens.vars installed-cmdline
cat session-said.log 2>/dev/null | grep -aE "WRONG|^drive" | cut -c1-500; rm -f session-said.log
exit $fail
