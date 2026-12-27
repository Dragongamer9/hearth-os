# Sourced after vm.sh: a USB stick with the small system, and a PC the real installer put on Btrfs from it.
btrfs_pc() { # IMG SIZE: installed, not started yet
  tiny_system; SYSTEM="$w/tiny.sqfs" "$here/disk.sh" "$out" "$w/usb.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4' >/dev/null
  rm -f "$1" "$w/bp.vars"; truncate -s "$2" "$1"; mkdir -p "$w/bp"
  echo '{"mode":"whole","disk":"/dev/vdc","files":"btrfs","id":"|THEPC|'$(($(stat -c %s "$1") / 512))'","user":{"name":"sam","full":"Sam","password":"correct horse"},"hostname":"sams-pc","timezone":"UTC","signin":"start","kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}' > "$w/bp/plan.json"
  steps bp-put "$w/bp/plan.json" < <(echo 'hearth-install run < /run/test/plan.json')
  SECONDS_MOST=1200 VARS="$w/bp.vars" "$here/run-disk.sh" "$w/usb.img" "$w/bp-put" "" -drive "file=$w/bp-put.steps,format=raw,if=virtio,readonly=on" -drive "file=$1,format=raw,if=none,id=t" -device virtio-blk-pci,drive=t,serial=THEPC,addr=0x1c || fail "installing with Btrfs"
  rm -f "$w/usb.img"; }
part_at() { sfdisk -J "$1" | python3 -c 'import json,sys; print(next(p[sys.argv[1]] for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"] == "HEARTH-DATA") * 512)' "$2"; }
