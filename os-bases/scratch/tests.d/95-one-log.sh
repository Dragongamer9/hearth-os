#!/usr/bin/env bash
# The one log everything goes into (LOGS.md): faults caused in a virtual PC are found in it, also after a power cut, with nothing personal in it, and
# neither a program that shouts nor a full drive breaks anything (session/one_log.py).   95-one-log.sh OUT [measure]
set -uo pipefail
out="$(realpath "$1")"; here="$(cd "$(dirname "$0")/.." && pwd)"; shift
rm -f one-log.img; DATA_MIB=3072 "$here/disk.sh" "$out" one-log.img 'good=a' empty || exit 1
# (as on somebody's PC, with a shell for the test on a line of its own)
at=$((2048 * 512)); mcopy -n -i "one-log.img@@$at" ::/hearth/a/cmdline one-log.cmd
sed 's/hearth.test=1//; s/$/ hearth.test.shell=ttyS1 hearth.desktop=before/' one-log.cmd | tr -d '\n' > one-log.new && mcopy -o -i "one-log.img@@$at" one-log.new ::/hearth/a/cmdline || exit 1
cp /usr/share/OVMF/OVMF_VARS_4M.fd one-log.vars
timeout 1500 python3 "$here/session/one_log.py" one-log.img one-log.vars "$@"; c=$?
rm -f one-log.*; exit $c
