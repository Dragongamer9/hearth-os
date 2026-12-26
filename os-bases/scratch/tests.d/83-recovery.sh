#!/usr/bin/env bash
# Hearth Recovery (init/src/recovery.rs): a PC that doesn't start any more is put right from the USB stick, with its files kept. Each kind of
# damage is made, seen (health), and put right; then the PC starts by itself. Also: another version, the display settings, files copied off,
# logs, and a factory reset next to Windows, whose partition stays byte for byte the same.   83-recovery.sh OUT
. "$(dirname "$0")/../install/vm.sh"
little_system
SYSTEM="$w/little.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
pc="$w/rec.img" v="$w/rec.vars"; rm -f "$pc" "$v" "$w/rec-stick.vars"; truncate -s 64G "$pc"
# (a person picks the stick in the PC's own start menu; here the stick is started by firmware with a list of its own, so the PC's list in $v stays)
stick() { # NAME (steps on stdin) [FILES]: from the stick, with the PC's drive as vdc
  steps "$1" "${@:2}"; rm -f "$w/rec-stick.vars"; SECONDS_MOST=900 VARS="${LIST:-$w/rec-stick.vars}" "$here/run-disk.sh" "$w/usb.img" "$w/$1" "" -drive "file=$w/$1.steps,format=raw,if=virtio,readonly=on" -drive "file=$pc,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c ${MORE:-}; }
S=/dev/vdc4
# Windows' partition first, then Hearth in the rest
sfdisk -q "$pc" <<'P'
label: gpt
size=4GiB, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, name="Basic data partition"
P
{ printf '\xeb\x52\x90NTFS    '; head -c 50000000 /dev/urandom; } | dd of="$pc" bs=1M seek=1 conv=notrunc iflag=fullblock status=none
windows() { dd if="$pc" bs=1M skip=1 count=4096 status=none | sha256sum; }; windows > "$w/win.before"
echo '{"mode":"beside","disk":"/dev/vdc","id":"|THEPC|134217728","user":{"name":"sam","full":"Sam Smith","password":"correct horse"},"hostname":"sams-pc","timezone":"America/Chicago","signin":"start","kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}' > "$w/plan.json"
LIST="$v" stick rec-put "$w/plan.json" < <(echo 'hearth-install run < /run/test/plan.json') || fail "installing"
S=/dev/vdc5
# (a start line Recovery made is an ordinary PC's: the test adds its own words, or it couldn't see or do anything)
tests_words() {
  local s e; e="$pc@@$(( $(at HEARTH-ESP) * 512 ))"
  for s in a b; do mcopy -n -i "$e" "::/hearth/$s/cmdline" "$w/line" 2>/dev/null || continue; grep -q 'root=PARTUUID=.*init=/init' "$w/line" || fail "system $s's start line: $(tr -d '\0' < "$w/line")"
    if ! grep -q hearth.test.run "$w/line"; then echo "$(tr -d '\0\n' < "$w/line") console=ttyS0 hearth.test=1 hearth.test.run=/dev/vdb loglevel=4" > "$w/line2"; mcopy -o -i "$e" "$w/line2" "::/hearth/$s/cmdline"; echo "(system $s starts as an ordinary PC does; the test's words added)"; fi; rm -f "$w/line"; done; }
at() { sfdisk -J "$pc" | python3 -c 'import json,sys; print(next(p["start"] for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"] == sys.argv[1]))' "$1"; }
starts() { # NAME: by itself, and sam's letter is there
  steps "$1" < <(echo 'f=/home/sam/Documents/letter; [ -e $f ] || [ ! -e /run/test/first ] || echo "Dear Mom" > $f; [ "$(cat $f)" = "Dear Mom" ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] && sync && echo STARTED-WITH-THE-LETTER; hearth-update status | head -4')
  [ "$1" != rec-first ] || { touch "$w/$1.d/first"; pack "$1"; }
  tests_words; SECONDS_MOST=600 VARS="$v" "$here/run-disk.sh" "$pc" "$w/$1" "$w/$1.steps" || fail "$1: it doesn't start"; has "$1" STARTED-WITH-THE-LETTER; }
starts rec-first
steps rec-more < <(echo 'mkdir -p /home/sam/.config/nimbus /home/sam/.cache; echo old > /home/sam/.cache/x; printf "NIMBUS_START_MODE=game\nNIMBUS_GAMESCOPE_ARGS=\"-W 1 -H 2 --hdr-enabled\"\n" > /home/sam/.config/nimbus/session.conf; echo qt > /home/sam/.config/nimbus/renderer; echo x > /home/sam/.config/nimbus/renderer-once; sync')
VARS="$v" "$here/run-disk.sh" "$pc" "$w/rec-more" "$w/rec-more.steps" || fail "settings"

# ---- looking changes nothing; everything is found
rm -f "$w/usb-drive.img"; truncate -s 300M "$w/usb-drive.img"; mkfs.vfat -F 32 -n MYSTICK "$w/usb-drive.img" >/dev/null
was="$(stat -c '%y %b' "$pc")"
MORE="-drive file=$w/usb-drive.img,format=raw,if=none,id=u -device virtio-blk-pci,drive=u,addr=0x1d" stick rec-look < <(cat <<'E2'
S=/dev/vdc5; hearth-recovery scan > /run/s; cat /run/s; jq -e --arg s $S '.systems | length == 1 and .[0].id == $s and .[0].hostname == "sams-pc" and .[0].users[0].name == "sam" and (.[0].deployments | length) == 2' /run/s || exit 1
hearth-recovery health $S > /run/h; cat /run/h; jq -e '.fix == null and (.checks[] | select(.id == "starts") | .state) == "ok" and (.checks[] | select(.id == "system") | .state) == "ok"' /run/h || exit 1
hearth-recovery factory-check $S | jq -e '.mode == "hearth" and (.others | length) == 1 and .user == "sam"' || exit 1
hearth-recovery copy-targets $S > /run/t; cat /run/t; [ "$(jq -r '.drives[0].part' /run/t)" = /dev/vdd ] && jq -e '[.drives[] | select(.part | test("vda|vdc"))] == []' /run/t || exit 1  # (vdb is the test's own)
echo LOOKED
E2
) || fail "looking"
has rec-look LOOKED; [ "$(stat -c '%y %b' "$pc")" = "$was" ] || fail "looking wrote to the drive"

# ---- the display settings, files copied to a USB drive, the logs sent (to a pretend log service on the stick)
MORE="-drive file=$w/usb-drive.img,format=raw,if=none,id=u -device virtio-blk-pci,drive=u,addr=0x1d" stick rec-tools < <(cat <<'E2'
S=/dev/vdc5; hearth-recovery reset-display $S --desktop > /run/r || exit 1; cat /run/r; jq -e '.users[0].changed | length == 3' /run/r || exit 1
hearth-recovery copy-home $S sam /dev/vdd || exit 1
cat > /run/srv.py <<'P'
import http.server
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        open('/run/sent', 'wb').write(self.rfile.read(int(self.headers['Content-Length']))); b = b'{"code": "TEST-1234"}'
        self.send_response(200); self.send_header('Content-Length', str(len(b))); self.end_headers(); self.wfile.write(b)
http.server.HTTPServer(('127.0.0.1', 8099), H).serve_forever()
P
python3 /run/srv.py & sleep 2; echo http://127.0.0.1:8099/v1/logs > /run/hearth/recovery-logs-url
hearth-recovery send-logs $S a test | tee /run/l; grep -q '"code":"TEST-1234"' /run/l || exit 1; grep -c . /run/sent; grep -q 'start 0: hearth-init.log' /run/sent || exit 1; grep -q '/home/sam' /run/sent && exit 1; kill %1; echo TOOLS-WORK
E2
) || fail "the tools"
has rec-tools TOOLS-WORK
mdir -i "$w/usb-drive.img" ::/Hearth-files-sam > "$w/copied"; mtype -i "$w/usb-drive.img" ::/Hearth-files-sam/Documents/letter | grep -qx 'Dear Mom' || fail "the letter wasn't copied"
mdir -i "$w/usb-drive.img" ::/Hearth-files-sam/.cache >/dev/null 2>&1 && fail "caches were copied"
steps rec-desk < <(echo 'cat /home/sam/.config/nimbus/session.conf; grep -qx NIMBUS_START_MODE=desktop /home/sam/.config/nimbus/session.conf && grep -q -- "--hdr-enabled" /home/sam/.config/nimbus/session.conf && [ "$(cat /home/sam/.config/nimbus/renderer)" = auto ] && [ ! -e /home/sam/.config/nimbus/renderer-once ] && [ "$(stat -c %U /home/sam/.config/nimbus/session.conf)" = sam ] && echo DISPLAY-RESET')
VARS="$v" "$here/run-disk.sh" "$pc" "$w/rec-desk" "$w/rec-desk.steps" || fail "after the display"; has rec-desk DISPLAY-RESET

# ---- the system's own settings as Hearth comes: what was changed goes (a copy is kept); Sam, the password and the name stay
steps rec-spoil < <(echo 'echo spoiled > /etc/motd; echo mine > /etc/my-own; sync')
VARS="$v" "$here/run-disk.sh" "$pc" "$w/rec-spoil" "$w/rec-spoil.steps" || fail "changing the settings"
stick rec-settings < <(echo 'hearth-recovery reset-system /dev/vdc5 | jq -e ".ok and .stayed > 5" && echo SETTINGS-BACK') || fail "the system's settings"; has rec-settings SETTINGS-BACK
steps rec-asnew "$here/install/test/signin.py" < <(echo '[ ! -e /etc/my-own ] && [ "$(cat /etc/motd 2>/dev/null)" != spoiled ] && [ "$(cat /home/sam/Documents/letter)" = "Dear Mom" ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] && python3 /run/test/signin.py sam "correct horse" | grep -q ^LET-IN && cat /data/system/etc/aside/recovery-*/my-own | grep -qx mine && echo AS-NEW-WITH-SAM')
VARS="$v" "$here/run-disk.sh" "$pc" "$w/rec-asnew" "$w/rec-asnew.steps" || fail "after the settings"; has rec-asnew AS-NEW-WITH-SAM

# ---- another version
stick rec-back < <(echo 'S=/dev/vdc5; hearth-recovery set-default $S 1 wrong && exit 1; hearth-recovery set-default $S 1 b && hearth-recovery scan | jq -e ".systems[0].deployments[0].checksum == \"b\"" && echo OTHER-VERSION') || fail "another version"
has rec-back OTHER-VERSION; starts rec-b; has rec-b 'running slot b'

# ---- damage. Each: made, seen, put right, started
esp="$pc@@$(( $(sfdisk -J "$pc" | python3 -c 'import json,sys; print(next(p["start"] for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"] == "HEARTH-ESP"))') * 512 ))"
cat > "$w/mend.sh" <<'E2'
S=/dev/vdc5; hearth-recovery health $S > /run/h; cat /run/h; jq -e '.fix.act == "update" and .title == "We found what'"'"'s wrong"' /run/h || { echo "NOT RIGHT: it isn't seen"; exit 1; }
hearth-recovery update $S || exit 1; hearth-recovery health $S | jq -e '[.checks[] | select(.id != "starts" and .state == "bad")] == []' && echo PUT-RIGHT
E2
broken() { # NAME: after the damage
  stick "$1-mend" < "$w/mend.sh" || fail "$1"; has "$1-mend" PUT-RIGHT; starts "$1-start"; windows | cmp - "$w/win.before" || fail "$1: Windows' partition changed"; echo "$1: seen, put right, started with the files there"
}
dd if=/dev/zero of="$pc" bs=512 seek="$(at HEARTH-SYSTEM-B)" count=20000 conv=notrunc status=none; broken rec-system
mdeltree -i "$esp" ::/hearth ::/EFI; broken rec-files
dd if=/dev/zero of="$pc" bs=512 seek="$(at HEARTH-ESP)" count=60000 conv=notrunc status=none; broken rec-esp
dd if=/dev/zero of="$pc" bs=512 seek="$(( $(at HEARTH-DATA) + 2 ))" count=2 conv=notrunc status=none; broken rec-data
# the start of the partition table gone (its copy at the drive's end is there), and the PC's own list forgotten
dd if=/dev/zero of="$pc" bs=512 seek=1 count=8 conv=notrunc status=none; rm -f "$v"
LIST="$v" stick rec-table < <(echo 'S=/dev/vdc5; hearth-recovery scan | jq -e ".systems | length == 1" && hearth-recovery update $S && echo PUT-RIGHT') || fail "the partition table"
has rec-table PUT-RIGHT; sfdisk --verify "$pc" 2>&1 | grep -q 'No errors' || fail "the partition table"; starts rec-table-start

# ---- a factory reset: Hearth's own partitions only
rm -f "$v"; LIST="$v" stick rec-reset < <(echo 'S=/dev/vdc5; hearth-recovery factory-reset $S whole && exit 1; hearth-recovery factory-reset $S hearth && hearth-recovery scan | jq -e ".systems | length == 1" && echo RESET') || fail "the factory reset"
has rec-reset RESET; windows | cmp - "$w/win.before" || fail "the factory reset changed Windows' partition"
steps rec-new < <(echo '[ ! -e /home/sam/Documents/letter ] && [ -d /home/sam/Documents ] && [ "$(cat /proc/sys/kernel/hostname)" = sams-pc ] && echo NEW-AGAIN')
VARS="$v" "$here/run-disk.sh" "$pc" "$w/rec-new" "$w/rec-new.steps" || fail "after the factory reset"; has rec-new NEW-AGAIN
rm -f "${w:?}"/{rec,usb,usb-drive}.img "${w:?}/little.sqfs" "${w:?}"/*.steps
echo "a damaged system, start-up files, start-up partition, files' partition and partition table each seen and put right from the stick, the PC then starting by itself with its files there; another version, display settings, files copied off, logs; a factory reset that leaves Windows byte for byte alone"
