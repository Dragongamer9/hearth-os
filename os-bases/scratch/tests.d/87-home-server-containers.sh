#!/usr/bin/env bash
# A home server's own server in a container after a move from Hearth OS on Debian (init/src/finish.rs, home.rs SERVER_DATA): Vaultwarden, with a real vault it made
# itself before the move and an account in it that nothing else would have. In the new Hearth, by itself after somebody signs in: Podman and the image are got,
# it answers with that account, from this Hearth's own copy; Debian's is untouched. Needs the internet.   87-home-server-containers.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
test_system
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
# ---- the vault, made by the same Vaultwarden that Debian's runs (hosts: hearth-oss-server)
kdf=123457 image="$(python3 - "$here/../../hosts/linux/desktop/shell/hearth-oss-server" <<'P'
import re, sys
print(':'.join(re.search(r"'vaultwarden': \{'image': '([^']+)', 'tag': '([^']+)'", open(sys.argv[1]).read()).groups()))
P
)"; sv="$w/server"; vault="$w/vault"; sudo rm -rf "${sv:?}" "${vault:?}"; mkdir -p "$vault" "$sv"/{add,etc/samba,etc/hearth,var/lib/hearth,home/.local/share/hearth}
serve() { sudo podman run -d --rm --name vault -p 127.0.0.1:18222:80 -v "$vault:/data" "$image" >/dev/null; for _ in $(seq 60); do curl -fsS -m 3 -o /dev/null http://127.0.0.1:18222/alive && return; sleep 1; done; fail "Vaultwarden doesn't run on the build machine"; }
serve; sudo podman stop vault >/dev/null
sudo python3 - "$vault/db.sqlite3" $kdf <<'P'
import sqlite3, sys
d = sqlite3.connect(sys.argv[1])
row = {}
for _, name, kind, notnull, default, _pk in d.execute('pragma table_info(users)').fetchall():
    if notnull and default is None:
        k = kind.upper()
        row[name] = 0 if 'INT' in k or 'BOOL' in k else b'' if 'BLOB' in k or 'BINARY' in k else '2026-01-01 00:00:00' if 'DATE' in k else ''
row.update({'uuid': '5d0b1c1e-6a53-4f0e-9d1e-0123456789ab', 'email': 'sam@example.test', 'name': 'Sam', 'client_kdf_type': 0, 'client_kdf_iter': int(sys.argv[2])})
d.execute('insert into users (%s) values (%s)' % (', '.join(row), ', '.join('?' * len(row))), list(row.values()))
d.commit()
P
serve; curl -fsS -m 8 -H 'Content-Type: application/json' -d '{"email": "sam@example.test"}' http://127.0.0.1:18222/identity/accounts/prelogin | grep -qE "\"kdfIterations\": ?$kdf" || fail "the vault doesn't give its account back even before the move"
sudo podman stop vault >/dev/null; sudo cp -a "$vault" "$sv/home/.local/share/hearth/vaultwarden"; sudo chown -R 1000:1000 "$sv/home"; sudo chmod 700 "$sv/home/.local/share/hearth/vaultwarden"
: > "$sv/add/passwd"; : > "$sv/add/group"; : > "$sv/add/shadow"; printf '[global]\n   workgroup = WORKGROUP\n' > "$sv/etc/samba/smb.conf"; echo '{}' > "$sv/etc/hearth/home-server.json"; echo '{}' > "$sv/var/lib/hearth/home-server-backups.json"
SERVER="$sv" "$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"
sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" > "$w/table.before"
move_steps; debian_starts deb0 "$pc" "$v"
steps try < <(echo "hearth-move look | jq -c '.systems[0] | {disk, id, uuid, homeServer: \"anyway\", kargs: [\"console=ttyS0\", \"hearth.test.shell=ttyS1\", \"hearth.desktop=before\"]}' > /run/plan; hearth-move run < /run/plan && echo MOVED")
from_stick move "$pc" try "$v" || fail "the move"; has move MOVED
(cd "$w" && timeout 2400 python3 "$here/session/moved_server.py" "$pc" "$v" 'correct horse' $kdf) 2>&1 | tee "$w/used.txt" || true
grep -q '^moved server: everything worked' "$w/used.txt" || { grep -a "WRONG" "$w/used.txt" | cut -c1-900 | head -6; echo "FAILED: the server in its container"; exit 1; }
cp "$w"/hearth-scratch-moved-*.png "$out/" 2>/dev/null || true
# (That was another kind of virtual PC, with the drive at another place on the board: this firmware has thrown its own line for it away and would put the new one
# after its shell. Which one starts first is looked at in 79 and 86; here a firmware that knows nothing starts what the drive itself says, and that's Debian too.)
# Somebody signed in and used the desktop, so its settings file may have been written again (with all that was in it).
export USED=1; rm -f "$v"; debian_starts deb1 "$pc" "$v"
from_stick undo "$pc" undo "$v" || fail "undoing"; has undo UNDONE
sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" | diff "$w/table.before" - || fail "the partitions aren't what they were"; table_right "$pc" "after undoing"
debian_starts deb2 "$pc" "$v"
rm -f "${w:?}"/{pc,stick}.img "${w:?}"/*.steps; sudo rm -rf "${sv:?}" "${vault:?}"
echo "Vaultwarden moved with its vault: got again by itself after signing in, it answers with the account made before the move, from this Hearth's own copy, open to nobody new; Debian's files the same before and after; undone. The other servers weren't tried"
