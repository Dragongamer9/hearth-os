#!/usr/bin/env bash
# A home server's two apps with databases after a move from Hearth OS on Debian (init/src/finish.rs, home.rs SERVER_DATA): Nextcloud (SQLite, its own web server's
# user) and Immich (PostgreSQL, three containers in one pod), each with an account and a file made before the move, by the very images Hearth uses, with
# the numbers rootless Podman gives their files. In the new Hearth, by itself after somebody signs in: both answer that account with that file; what's
# added there isn't on Debian. Needs the internet.   91-home-server-databases.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm jq; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
sv="$w/server"; h="$sv/home"; sudo rm -rf "${sv:?}"; mkdir -p "$sv"/{add,etc/samba,etc/hearth,var/lib/hearth} "$h"/.local/{share/hearth/nextcloud,state/nimbus/oss-server} "$h/.config/nimbus" "$h/.config/systemd/user/timers.target.wants" "$h/Server apps/Immich"/{library,database}
shell="$here/../../hosts/linux/desktop/shell"; get() { python3 - "$shell" "$1" <<'P'
import importlib.machinery, importlib.util, sys
sys.path.insert(0, sys.argv[1])
def load(n):
    l = importlib.machinery.SourceFileLoader(n.replace('-', '_'), sys.argv[1] + '/' + n); m = importlib.util.module_from_spec(importlib.util.spec_from_loader(l.name, l)); l.exec_module(m); return m
if sys.argv[2] == 'nextcloud':
    s = load('hearth-oss-server').SERVERS['nextcloud']; print(s['image'] + ':' + s['tag'])
else:
    print(*load('hearth-server-apps').CATALOG['immich']['images'], sep='\n')
P
}
answers() { local _; for _ in $(seq 120); do curl -fsS -m 4 -o /dev/null "$1" 2>/dev/null && return; sleep 2; done; sudo podman ps -a; sudo podman logs --tail 20 "$2" 2>&1; fail "$2 doesn't answer, even before the move"; }
word='long words of sam 7'; echo "written on Debian" > "$w/letter.txt"
# ---- Nextcloud
sudo podman run -d --name nc -p 127.0.0.1:18090:80 -v "$h/.local/share/hearth/nextcloud:/var/www/html" -e SQLITE_DATABASE=nextcloud -e NEXTCLOUD_ADMIN_USER=sam -e "NEXTCLOUD_ADMIN_PASSWORD=$word" -e 'NEXTCLOUD_TRUSTED_DOMAINS=localhost 127.0.0.1' "$(get nextcloud)" >/dev/null
answers http://127.0.0.1:18090/status.php nc; for _ in $(seq 60); do curl -fsS -m 4 http://127.0.0.1:18090/status.php | grep -q '"installed":true' && break; sleep 2; done
curl -fsS -m 30 -u "sam:$word" -T "$w/letter.txt" http://127.0.0.1:18090/remote.php/dav/files/sam/letter.txt || fail "Nextcloud doesn't take a file, even before the move"
sudo podman stop -t 30 nc >/dev/null; sudo podman rm nc >/dev/null; : > "$h/.local/state/nimbus/oss-server/nextcloud.ready"; ln -s /usr/lib/systemd/user/hearth-nextcloud.timer "$h/.config/systemd/user/timers.target.wants/hearth-nextcloud.timer"
# ---- Immich, as hearth-server-apps starts it
mapfile -t img < <(get immich); i="$h/Server apps/Immich"; db=w0rds-of-the-database
sudo podman pod create --name im -p 127.0.0.1:12283:2283 >/dev/null
sudo podman run -d --name im-db --pod im -e POSTGRES_USER=immich -e POSTGRES_DB=immich -e POSTGRES_PASSWORD=$db -v "$i/database:/var/lib/postgresql/data" "${img[1]}" >/dev/null; sudo podman run -d --name im-redis --pod im "${img[2]}" >/dev/null
sudo podman run -d --name im-server --pod im -e DB_HOSTNAME=127.0.0.1 -e REDIS_HOSTNAME=127.0.0.1 -e DB_USERNAME=immich -e DB_DATABASE_NAME=immich -e DB_PASSWORD=$db -e IMMICH_MACHINE_LEARNING_ENABLED=false -v "$i/library:/data" "${img[0]}" >/dev/null
answers http://127.0.0.1:12283/api/server/ping im-server
curl -fsS -m 20 -H 'Content-Type: application/json' -d "{\"email\": \"sam@example.test\", \"password\": \"$word\", \"name\": \"Sam\"}" http://127.0.0.1:12283/api/auth/admin-sign-up >/dev/null || fail "Immich makes no account, even before the move"
tok="$(curl -fsS -m 20 -H 'Content-Type: application/json' -d "{\"email\": \"sam@example.test\", \"password\": \"$word\"}" http://127.0.0.1:12283/api/auth/login | jq -r .accessToken)"
python3 -c "
import os,struct,zlib,sys
c=lambda t,d: struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
open(sys.argv[1],'wb').write(b'\x89PNG\r\n\x1a\n'+c(b'IHDR',struct.pack('>IIBBBBB',64,64,8,2,0,0,0))+c(b'IDAT',zlib.compress(b''.join(b'\0'+os.urandom(192) for _ in range(64))))+c(b'IEND',b''))" "$w/photo.png"
photo="$(curl -fsS -m 60 -H "Authorization: Bearer $tok" -F "assetData=@$w/photo.png" -F deviceAssetId=one -F deviceId=test -F fileCreatedAt=2026-01-02T03:04:05.000Z -F fileModifiedAt=2026-01-02T03:04:05.000Z http://127.0.0.1:12283/api/assets | jq -r .id)"; [ ${#photo} -gt 20 ] || fail "Immich takes no photo, even before the move: $photo"
sleep 5; sudo podman stop -t 30 im-server im-redis im-db >/dev/null; sudo podman pod rm -f im >/dev/null
echo '{"apps": {"immich": {"on": true}}}' > "$h/.config/nimbus/server-apps.json"; echo "{\"immich\": {\"db\": \"$db\"}}" > "$h/.local/state/nimbus/server-apps-secrets.json"; chmod 600 "$h/.local/state/nimbus/server-apps-secrets.json"
# (its service as Debian's Mantel wrote it when Mantel came from the Hearth Store: with the path of that copy, which isn't in the new Hearth)
u="$h/.config/systemd/user"; printf '[Unit]\nDescription=Hearth server app: %%i\n[Service]\nExecStart=/usr/bin/python3 /home/sam/.local/share/hearth/parts/mantel/shell/hearth-server-apps run %%i\n' > "$u/hearth-app@.service"
printf '[Unit]\nDescription=Hearth server app %%i, a minute after sign-in\n[Timer]\nOnStartupSec=1min\n[Install]\nWantedBy=timers.target\n' > "$u/hearth-app@.timer"; ln -s "/home/sam/.config/systemd/user/hearth-app@.timer" "$u/timers.target.wants/hearth-app@immich.timer"
# Rootless Podman's numbers: root in a container is sam (1000), anybody else there the 600000s (/etc/subuid on that Debian).
sudo python3 - "$h" <<'P'
import os, sys
new = lambda n: 1000 if n == 0 else 600000 + n - 1
own = os.stat(sys.argv[1]).st_uid
for d, ds, fs in os.walk(sys.argv[1]):
    for f in [d] + [os.path.join(d, x) for x in fs] + [os.path.join(d, x) for x in ds if os.path.islink(os.path.join(d, x))]:
        s = os.lstat(f); m = s.st_mode
        in_box = any(x in f for x in ('/hearth/nextcloud', '/Immich/library', '/Immich/database'))
        os.lchown(f, *((new(s.st_uid), new(s.st_gid)) if in_box and s.st_uid != own else (1000, 1000)))
        if not os.path.islink(f):
            os.chmod(f, m & 0o7777)
P
sudo podman rmi -af >/dev/null 2>&1 || true; df -h . | tail -1
: > "$sv/add/passwd"; : > "$sv/add/group"; : > "$sv/add/shadow"; printf '[global]\n   workgroup = WORKGROUP\n' > "$sv/etc/samba/smb.conf"; echo '{}' > "$sv/etc/hearth/home-server.json"; echo '{}' > "$sv/var/lib/hearth/home-server-backups.json"
test_system; export USED=1; SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
PLAIN_SERVER=1 SERVER="$sv" "$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"; move_steps; debian_starts deb0 "$pc" "$v"
steps try < <(echo "hearth-move look | jq -c '.systems[0] | {disk, id, uuid, homeServer: \"anyway\", kargs: [\"console=ttyS0\", \"hearth.test.shell=ttyS1\", \"hearth.desktop=before\"]}' > /run/plan; hearth-move run < /run/plan && echo MOVED")
from_stick move "$pc" try "$v" || fail "the move"; has move MOVED
(cd "$w" && timeout 3600 python3 "$here/session/moved_data.py" "$pc" "$v" 'correct horse' "$word" "$photo" "$(sha256sum < photo.png | cut -d' ' -f1)") 2>&1 | tee "$w/used.txt" || true
grep -q '^moved data: everything worked' "$w/used.txt" || { grep -a "WRONG" "$w/used.txt" | cut -c1-900 | head -8; echo "FAILED: the apps with databases"; exit 1; }
rm -f "${w:?}"/{pc,stick}.img "${w:?}"/*.steps; sudo rm -rf "${sv:?}"
echo "Nextcloud and Immich moved with what was in them: got again by themselves after signing in, each answers the account from before with its file; new things there aren't on Debian, whose files are all what they were"
