#!/usr/bin/env bash
# Red flag 2 in a move from Hearth OS on Debian: whatever becomes of the PC's own start-up list, Debian goes on starting until somebody says "keep", and
# something of Hearth's always does. The list is said before the move, after it, and at every start: with only lines the firmware made up (which it
# throws away when a drive or stick changes its place), after a move by a stick at another place, with everything forgotten (a battery, a BIOS update), with only
# Debian's line forgotten, and after "keep" with everything forgotten.   94-start-up-list.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
sudo apt-get install -y -qq python3-virt-firmware >/dev/null; little_system
SYSTEM="$w/little.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
"$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="${w:?}/pc.vars"; rm -f "${v:?}"; move_steps
steps new < <(echo 'sleep 6; echo "LIST $(hearth-move list)"; [ -d /data/system ] && echo NEW-IS-HERE; hearth-move status')
steps keep < <(echo 'hearth-move keep; echo "LIST $(hearth-move list)"; echo KEPT-IT')
steps again < <(echo "echo \"LIST before \$(hearth-move list)\"; hearth-move look > /run/look; jq -c '$PLAN' /run/look > /run/plan; hearth-move run < /run/plan && echo MOVED; echo \"LIST after \$(hearth-move list)\"")
lists() { echo "$1: $(said "$1" | grep -ao 'LIST .*' | cut -c1-900 | tr '\n' ' ')"; }
debian() { debian_starts "$1" "$pc" "$v"; lists "$1"; }
new() { start_it "$1" "$pc" "${2:-new}" "$v" || true; has "$1" "${3:-NEW-IS-HERE}"; lists "$1"; }
line_of() { said "$1" | grep -ao 'LIST .*' | tail -1 | tr '|' '\n' | grep -F "$2" | grep -oE '[0-9A-F]{4}' | head -1; }     # the number of a line, by its name
# ---- the list only has what the firmware made up
debian l0
from_stick l1 "$pc" again "$v" || fail "the move"; has l1 MOVED; lists l1; has l1 "Hearth OS (Debian) (a program)"
new l2; debian l3; debian l4
# ---- once more, by a stick on a PC with other things plugged in: the drive's made-up line isn't the same one any more
pick_stick "$v" "$w/stick.img"; SECONDS_MOST=1500 VARS="$v" "$here/run-disk.sh" "$w/stick.img" "$w/l5" "" $(move_disk "$pc" "$w/again.steps") -device qemu-xhci -device virtio-scsi-pci || fail "once more"; has l5 MOVED; lists l5
[ "$(said l5 | grep -ao 'LIST after .*' | tr '|' '\n' | grep -c 'Hearth OS (Debian)')" = 1 ] || fail "Debian's line is there twice"
new l6; debian l7
# ---- everything forgotten
rm -f "${v:?}"; debian l8; debian l9
# ---- there again after one more look; then only Debian's line and the made-up ones are forgotten: this Hearth's is the only one left
from_stick l10 "$pc" again "$v" || fail "after everything was forgotten"; has l10 MOVED; lists l10; new l11; debian l12
n="$(line_of l12 'Hearth OS (Debian)')"; [ -n "$n" ] || fail "Debian's line isn't there"; virt-fw-vars --inplace "$v" --delete "Boot$n" >/dev/null 2>&1 || fail "the line can't be taken out"
for x in $(said l12 | grep -ao 'LIST .*' | tr '|' '\n' | grep -v 'a program' | sed -nE 's/^ ?([0-9A-F]{4})\*? .*/\1/p'); do virt-fw-vars --inplace "$v" --delete "Boot$x" >/dev/null 2>&1 || true; done
start_it l13 "$pc" new "$v" || true; lists l13
# (it may start once: then it puts Debian's line in again, and the next start is Debian's)
if said l13 | grep -q NEW-IS-HERE; then has l13 "Hearth OS (Debian) (a program)"; debian l14; else has l13 DEBIAN-STARTED; echo "(the firmware found Debian by itself)"; fi
# ---- kept, and then everything forgotten: something of Hearth's starts, and "keep" can be said again
from_stick l15 "$pc" again "$v" || fail "once more, to keep it"; new l16 keep KEPT-IT; new l17; new l18
said l18 | grep -a '"first":true' >/dev/null || fail "it isn't first after keep"
rm -f "${v:?}"; debian l19
from_stick l20 "$pc" again "$v" || fail "after that"; new l21; from_stick l22 "$pc" again "$v" || fail "and again"; new l23 keep KEPT-IT; new l24
from_stick l25 "$pc" undo "$v" || fail "undoing"; has l25 UNDONE; debian l26
rm -f "${w:?}"/pc.img "${w:?}"/stick.img "${w:?}"/*.steps
echo "Debian started after every change of the PC's list until 'keep' was said, also with all of it or only its own line forgotten; after 'keep' something of Hearth's always did"
