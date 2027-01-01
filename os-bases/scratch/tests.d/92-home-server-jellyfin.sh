#!/usr/bin/env bash
# Jellyfin after a move from Hearth OS on Debian, with a library made before it (init/src/server.rs, finish.rs): the maker's own program as Hearth's helper gets
# it, an account, a library on the person's Films and one film in it. In the new Hearth it starts with the PC, before anybody signs in and without getting
# anything again; the account from before sees the film.   92-home-server-jellyfin.sh OUT
. "$(dirname "$0")/../install/vm.sh"; . "$(dirname "$0")/../install/vm-move.sh"
for p in "linux-modules-extra-$(uname -r)" qemu-system-modules-opengl qemu-system-gui libgl1-mesa-dri libegl1 libegl-mesa0 libgles2 libgbm1 tesseract-ocr netpbm jq ffmpeg; do sudo apt-get install -y -qq "$p" >/dev/null 2>&1 || echo "couldn't install $p"; done
sudo modprobe vgem 2>/dev/null || true; sudo udevadm settle || true; sudo chmod 666 /dev/dri/* 2>/dev/null || true
[ ! -e /var/lib/hearth/jellyfin ] && [ ! -e /var/home/sam ] || fail "this machine has a Hearth of its own: only on a build machine"
sv="$w/server"; h="$sv/home"; sudo rm -rf "${sv:?}"; mkdir -p "$sv"/{add,etc/samba,etc/hearth,var/lib/hearth} "$h/.config/nimbus" "$h/Films/A Small Film (2020)"
word='long words of sam 7'; ffmpeg -v error -f lavfi -i testsrc=size=320x240:rate=10:duration=5 -c:v mpeg4 "$h/Films/A Small Film (2020)/A Small Film (2020).mkv" || fail "no film"
# ---- as Hearth's helper on Debian does it, at the very same places
sudo python3 "$here/../../os/system_files/usr/libexec/nimbus/hearth-home-server-helper" app install-run jellyfin | tail -1; a=/var/lib/hearth/apps/jellyfin/jellyfin; d=/var/lib/hearth/jellyfin; [ -x $a/jellyfin ] || fail "Jellyfin wasn't got"
sudo mkdir -p $d/{data,config,cache,log} /var/home; sudo cp -a "$h" /var/home/sam; sudo chown -R "$(id -u):$(id -g)" $d /var/home/sam
HOME=$d $a/jellyfin --datadir $d/data --configdir $d/config --cachedir $d/cache --logdir $d/log --webdir $a/jellyfin-web --ffmpeg /usr/bin/ffmpeg > "$w/jellyfin.log" 2>&1 & jf=$!
u=http://127.0.0.1:8096; for _ in $(seq 90); do curl -fsS -m 3 -o /dev/null $u/System/Info/Public 2>/dev/null && break; sleep 2; done
as='Authorization: MediaBrowser Client="test", Device="test", DeviceId="test", Version="1"'; j='Content-Type: application/json'
ask() { curl -fsS -m 30 -H "$as${tok:+, Token=\"$tok\"}" -H "$j" "$@"; }
tok=''; for _ in $(seq 30); do ask $u/Startup/User >/dev/null 2>&1 && break; sleep 2; done
ask -d '{"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"}' $u/Startup/Configuration && ask -d "{\"Name\": \"sam\", \"Password\": \"$word\"}" $u/Startup/User && ask -X POST $u/Startup/Complete || { tail -20 "$w/jellyfin.log"; fail "Jellyfin isn't set up, even before the move"; }
tok="$(ask -d "{\"Username\": \"sam\", \"Pw\": \"$word\"}" $u/Users/AuthenticateByName | jq -r .AccessToken)"
ask -d '{"LibraryOptions": {"EnableInternetProviders": false, "PathInfos": [{"Path": "/var/home/sam/Films"}]}}' "$u/Library/VirtualFolders?name=Films&collectionType=movies&refreshLibrary=true" || fail "no library"
sleep 3; ask -X POST $u/Library/Refresh || true
for _ in $(seq 60); do ask "$u/Items?recursive=true&includeItemTypes=Movie" | grep -q 'A Small Film' && break; sleep 2; done; ask "$u/Items?recursive=true&includeItemTypes=Movie" | grep -q 'A Small Film' || { ask $u/Library/VirtualFolders; echo; ask "$u/Items?recursive=true" | head -c 1500; echo; ls -laR /var/home/sam/Films; grep -vi "request finished" "$w/jellyfin.log" | tail -25 | cut -c1-300; fail "the film isn't in the library, even before the move"; }
tok=''; kill $jf; wait $jf 2>/dev/null || true
sudo cp -a /var/lib/hearth/{jellyfin,apps} "$sv/var/lib/hearth/"; sudo cp -a /var/lib/hearth/*.json "$sv/var/lib/hearth/" 2>/dev/null || true; sudo rm -rf /var/lib/hearth/{jellyfin,apps} /var/home/sam
echo '{"media": {"on": true, "reach": "home"}}' > "$h/.config/nimbus/home-server.json"; echo '{"media": {"on": true, "reach": "home"}}' > "$sv/etc/hearth/home-server.json"; sudo chown -R 1000:1000 "$h"
: > "$sv/add/passwd"; : > "$sv/add/group"; : > "$sv/add/shadow"; printf '[global]\n   workgroup = WORKGROUP\n' > "$sv/etc/samba/smb.conf"; echo '{}' | sudo tee "$sv/var/lib/hearth/home-server-backups.json" >/dev/null
test_system; export USED=1; SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
PLAIN_SERVER=1 SERVER="$sv" OWNED=hearth/jellyfin "$here/install/debian-disk.sh" "$out" "$w/pc.img"; pc="$w/pc.img"; v="$w/pc.vars"; rm -f "$v"; move_steps; debian_starts deb0 "$pc" "$v"
steps try < <(echo "hearth-move look | jq -c '.systems[0] | {disk, id, uuid, homeServer: \"anyway\", kargs: [\"console=ttyS0\", \"hearth.test.shell=ttyS1\", \"hearth.desktop=before\"]}' > /run/plan; hearth-move run < /run/plan && echo MOVED")
from_stick move "$pc" try "$v" || fail "the move"; has move MOVED
(cd "$w" && timeout 2400 python3 "$here/session/moved_jellyfin.py" "$pc" "$v" 'correct horse' "$word") 2>&1 | tee "$w/used.txt" || true
grep -q '^moved jellyfin: everything worked' "$w/used.txt" || { grep -a "WRONG" "$w/used.txt" | cut -c1-900 | head -8; echo "FAILED: Jellyfin"; exit 1; }
rm -f "${w:?}"/{pc,stick}.img "${w:?}"/*.steps; sudo rm -rf "${sv:?}"
echo "Jellyfin moved with its library: it starts with the PC, before anybody signs in, the account from before sees the film from before; Debian's own is what it was"
