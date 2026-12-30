#!/usr/bin/env bash
# Hearth Recovery used by hand from the stick's start menu, on a PC with Hearth OS from scratch: with a finger and with a controller, and what it does is
# really done (session/recovery_by_hand.py). What each kind of damage looks like and how it's put right: 83-recovery.sh.   93-recovery-by-hand.sh OUT
. "$(dirname "$0")/../install/vm.sh"
for p in "linux-modules-extra-$(uname -r)" tesseract-ocr netpbm; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
rustup target add x86_64-unknown-linux-musl >/dev/null 2>&1; rustc --edition 2024 -O --target x86_64-unknown-linux-musl -o "$w/hands.img" "$here/install/test/hands.rs"; truncate -s 8M "$w/hands.img"
test_system; SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/put.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
pc="$w/rh.img"; rm -f "$pc"; truncate -s 64G "$pc"; mkdir -p "$w/rh-put.d"
echo '{"mode":"whole","disk":"/dev/vdc","id":"|THEPC|134217728","user":{"name":"sam","full":"Sam Smith","password":"correct horse"},"hostname":"sams-pc","timezone":"America/Chicago","signin":"start","kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}' > "$w/plan.json"
steps rh-put "$w/plan.json" < <(echo 'hearth-install run < /run/test/plan.json && echo PUT')
SECONDS_MOST=900 "$here/run-disk.sh" "$w/put.img" "$w/rh-put" "" -drive "file=$w/rh-put.steps,format=raw,if=virtio,readonly=on" -drive "file=$pc,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c || fail "installing"; has rh-put PUT
rm -f "$w/put.img"; steps rh-mark < <(echo 'echo "0.0.0.0 broken" >> /etc/hosts; echo "Dear Mom" > /home/sam/letter; sync; echo MARKED')
SECONDS_MOST=600 "$here/run-disk.sh" "$pc" "$w/rh-mark" "$w/rh-mark.steps" || fail "its first start"; has rh-mark MARKED
SYSTEM="$w/system.sqfs" HEARTH_REAL=1 "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'console=ttyS0 hearth.test.shell=ttyS1 hearth.desktop=before'; cp /usr/share/OVMF/OVMF_VARS_4M.fd "$w/recovery.fd"
(cd "$w" && timeout 1500 python3 "$here/session/recovery_by_hand.py" stick.img rh.img hands.img) 2>&1 | tee "$w/used.txt" || true
grep -q '^recovery by hand: everything worked' "$w/used.txt" || { grep -a WRONG "$w/used.txt" | cut -c1-900 | head -8; echo "FAILED: Recovery by hand"; exit 1; }
steps rh-after < <(echo '! grep -q broken /etc/hosts && [ "$(cat /home/sam/letter)" = "Dear Mom" ] && grep -q "^sam:" /etc/passwd && [ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] && echo PUT-BACK')
# (a start line Recovery made is an ordinary PC's: the test's own words go in again)
e="$pc@@$(( $(sfdisk -J "$pc" | jq -r '.partitiontable.partitions[] | select(.name == "HEARTH-ESP") | .start') * 512 ))"; mcopy -n -i "$e" ::/hearth/a/cmdline "$w/line"; grep -q hearth.test.run "$w/line" || { echo "$(tr -d '\0\n' < "$w/line") console=ttyS0 hearth.test=1 hearth.test.run=/dev/vdb loglevel=4" > "$w/line2"; mcopy -o -i "$e" "$w/line2" ::/hearth/a/cmdline; }
SECONDS_MOST=600 "$here/run-disk.sh" "$pc" "$w/rh-after" "$w/rh-after.steps" || fail "it doesn't start after it"; has rh-after PUT-BACK
rm -f "${w:?}"/{rh,stick,hands}.img; echo "Recovery picked in the stick's start menu and used with a finger and a controller: the system's settings were really put back, sam, the letter and the PC's name stayed, and the PC starts"
