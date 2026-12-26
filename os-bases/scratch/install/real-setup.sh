# The Hearth OS on Debian people have (its released image, put on by its own installer engine) on a drive ($pc, its firmware's list in $v), used
# by Sam: files, a saved password, a Flatpak app, a Wi-Fi network, a Steam library, and the browser. Sourced after vm.sh and vm-move.sh, with
# $2 the image. deb NAME [STEPS]: starts it, and everything of Sam's has to be there.
IMAGE="$2"; repo="$(cd "$here/../.." && pwd)"; pc="$w/real.img" v="$w/real.vars"; export MEM=4096
test_system
# ---- a small Flatpak, as in tests.d/50-apps.sh
R=fun.hearthos.TestRuntime; rt="$w/rt" ap="$w/ap" rp="$w/flatpak-repo"; rm -rf "${rt:?}" "${ap:?}" "${rp:?}"; mkdir -p "$rt/files/bin" "$ap/files/bin" "$ap/export"
printf '[Runtime]\nname=%s\nruntime=%s/x86_64/1\nsdk=%s/x86_64/1\n' $R $R $R > "$rt/metadata"; cp "$out/uutils/bin/coreutils" "$out/brush/bin/brush" "$rt/files/bin/"; ln -s coreutils "$rt/files/bin/cat"; ln -s brush "$rt/files/bin/sh"
printf '[Application]\nname=fun.hearthos.Test\nruntime=%s/x86_64/1\nsdk=%s/x86_64/1\ncommand=hello\n' $R $R > "$ap/metadata"; printf '#!/bin/sh\necho "THE-APP-RUNS"\n' > "$ap/files/bin/hello"; chmod 755 "$ap/files/bin/hello"
flatpak build-export --runtime --files=files -s test "$rp" "$rt" 1 >/dev/null; flatpak build-export -s test "$rp" "$ap" stable >/dev/null
# ---- Debian on the drive
sudo skopeo copy -q "containers-storage:$IMAGE" "oci:$w/oci:hearth" || fail "the image"; sudo podman rmi -f "$IMAGE" >/dev/null 2>&1 || true; echo "$IMAGE" > "$w/oci.ref"
rm -f "$pc" "$v"; truncate -s 120G "$pc"; loop="$(sudo losetup -fP --show "$pc")"
printf '{"mode":"whole","disk":"%s","user":{"name":"sam","full":"Sam Smith","password":"correct horse"},"hostname":"sams-tower","timezone":"Europe/Berlin","edition":"peppermint","firmware":false,"signin":"start","kargs":["console=ttyS0,115200","console=tty0","plymouth.ignore-serial-consoles"]}' "$loop" \
  | sudo podman run --rm -i --privileged --pid=host --net=host -v /dev:/dev -v /run/udev:/run/udev -v "$repo/os/live/src:/src:ro" -v "$w/oci:/usr/share/hearth/image:ro" -v "$w/oci.ref:/usr/share/hearth/image.ref:ro" \
    -e HEARTH_INSTALL_TEST=1 --security-opt label=disable quay.io/fedora/fedora-bootc:43 sh -c 'dnf -y -q install dosfstools e2fsprogs btrfs-progs efibootmgr openssl >/dev/null 2>&1; exec /src/hearth-install run' > "$w/debian-install.txt" 2>&1 || true
grep -q '^result: ' "$w/debian-install.txt" || { grep -v '^stage: ' "$w/debian-install.txt" | tail -12; fail "Debian's own install"; }
sudo rm -rf "$w/oci"; sudo podman system prune -af >/dev/null 2>&1 || true
# a job of the test's in it, at each start: it runs what's on the second disk, and turns off
m="$w/at"; mkdir -p "$m"; sudo partx -u "$loop" 2>/dev/null || true; sudo mount -o subvol=root "${loop}p3" "$m"; dep="$(sudo sh -c "ls -d $m/ostree/deploy/default/deploy/*.0 | head -1")"
sudo mkdir -p "$m/ostree/deploy/default/var/lib/hearth-ci" "$dep/etc/systemd/system/multi-user.target.wants"
sudo tee "$m/ostree/deploy/default/var/lib/hearth-ci/job.sh" >/dev/null <<'J'
#!/bin/bash
exec > >(sed -u 's/^/[debian] /' > /dev/ttyS0) 2>&1
mkdir -p /run/test; mount -o ro /dev/vdb /run/test; echo "DEBIAN-STARTED: $(. /etc/os-release; echo "$PRETTY_NAME"), $(systemctl --failed --no-legend --plain | awk '{print $1}' | tr '\n' ' ')"
if [ -f /run/test/run.sh ]; then bash /run/test/run.sh && echo DEBIAN-STEPS-DONE || echo "DEBIAN-FAILED: the steps"; fi
sync; sleep 1; systemctl poweroff
J
sudo tee "$dep/etc/systemd/system/hearth-ci.service" >/dev/null <<'U'
[Unit]
After=multi-user.target
[Service]
ExecStart=/bin/bash /var/lib/hearth-ci/job.sh
U
sudo ln -sf /etc/systemd/system/hearth-ci.service "$dep/etc/systemd/system/multi-user.target.wants/hearth-ci.service"
# (a sign-in on the serial line would cut off the job that writes there)
sudo ln -sfn /dev/null "$dep/etc/systemd/system/serial-getty@ttyS0.service"
for u in display-manager sddm hearth-greetd greetd nimbus-autologin; do sudo ln -sfn /dev/null "$dep/etc/systemd/system/$u.service"; done
sync; sudo umount "$m"; sudo losetup -d "$loop"
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
read -r s_first s_size s_id < <(sfdisk -J "$w/stick.img" | python3 -c 'import json,sys; p=next(p for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"]=="HEARTH-ESP"); print(p["start"], p["size"], p["uuid"])')
stick_next="python3 /run/test/next-stick.py $s_id $s_first $s_size"; cp "$here/install/test/next-stick.py" "$w/"
# ---- used by Sam; and what's compared from then on
cat > "$w/theirs.sh" <<'S'
# (what Sam has, by its content; the drives' letters are both systems' and may get more: tests.d/78) theirs HOME
theirs() { ( cd "$1" && find . -type f \( -path './Documents/*' -o -path './.config/*' -o -path './.local/share/nimbus/desktop.json' -o -path './.local/share/nimbus/link/identity.key' -o -path './.local/share/Steam/*' -o -path './.var/*' \) ! -path '*/pulse/*' ! -path '*/dconf/*' ! -name '*.log' ! -name 'cookie' ! -name 'drive-letters.json*' | LC_ALL=C sort | while read -r f; do echo "$(sha256sum < "$f" | cut -c1-16) $(stat -c '%u:%g:%a' "$f") $f"; done ); }
all_there() { # HOME: their files, the saved password, the app
  theirs "$1" > /run/theirs.now; diff "$1/.was" /run/theirs.now > /run/theirs.diff || { echo "NOT RIGHT: something of theirs changed: $(grep '^[<>]' /run/theirs.diff | head -12 | tr '\n' '|')"; return 1; }
  s="$(python3 /run/test/as.py sam 'correct horse' secret-tool lookup app test)"; [ "$s" = 'a saved word' ] || { echo "NOT RIGHT: the saved password is '$s'"; return 1; }
  a="$(python3 /run/test/as.py sam 'correct horse' flatpak run fun.hearthos.Test 2>&1)"; case "$a" in *THE-APP-RUNS*) ;; *) echo "NOT RIGHT: the app says '$a'"; return 1 ;; esac
  link_same "$1" || return 1
  echo ALL-OF-SAMS-THERE; }
# Hearth Link's name for this PC (its key) is the one Sam's other devices know, and the device it's paired with is still there. A new key would
# unpair them all.
link_same() { local i; i="$(python3 /run/test/as.py sam 'correct horse' hearth-link id 2>&1 | tail -1)"
  [ -n "$i" ] && [ "$i" = "$(cat "$1/.was-link")" ] || { echo "NOT RIGHT: Hearth Link's name for this PC is '$i', not '$(cat "$1/.was-link")'"; return 1; }
  # (a newer Hearth Link keeps a second copy of the key beside it, an older one on Debian doesn't: when it's there it's the same key)
  [ ! -e "$1/.local/share/nimbus/link/identity.key.bak" ] || cmp "$1/.local/share/nimbus/link/identity.key" "$1/.local/share/nimbus/link/identity.key.bak" || { echo "NOT RIGHT: the key's second copy is another key"; return 1; }
  python3 -c 'import json,sys; sys.exit(not any(x["name"] == "Sams laptop" and x["id"] == sys.argv[2] for x in json.load(open(sys.argv[1]))))' "$1/.local/share/nimbus/link/peers.json" "$PEER" || { echo "NOT RIGHT: the paired device is gone"; return 1; }
  echo "LINK-SAME ${i:0:12}"; }
PEER=d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a
S
steps real-first "$here/install/as.py" "$w/theirs.sh" "$w/flatpak-repo" "$w/next-stick.py" < <(cat <<'S'
. /run/test/theirs.sh; h=/var/home/sam; g="$h/.local/share/Steam/steamapps/common/Pretend"
mkdir -p $h/Documents "$g" $h/.config/nimbus; echo 'Dear Mom' > $h/Documents/letter; head -c 200000000 /dev/urandom > "$g/data"; echo '{"mine": 1}' > $h/.config/nimbus/mine.json; ln -sfn $h/Documents $h/Papers; chown -R 1000:1000 $h
nmcli connection add type wifi con-name Home ssid Home wifi-sec.key-mgmt wpa-psk wifi-sec.psk 'not a real one' >/dev/null || exit 1
flatpak --system remote-add --if-not-exists --no-gpg-verify test file:///run/test/flatpak-repo && flatpak --system install -y --noninteractive test fun.hearthos.Test || exit 1
printf 'a saved word' | python3 /run/test/as.py sam 'correct horse' secret-tool store --label=Test app test || exit 1
# Hearth Link: Debian's own makes this PC's key; one device is paired
python3 /run/test/as.py sam 'correct horse' hearth-link id | tail -1 > $h/.was-link; [ "$(wc -c < $h/.was-link)" -gt 40 ] || { echo "Hearth Link gives no name: $(cat $h/.was-link)"; exit 1; }
echo '[{"id": "'$PEER'", "name": "Sams laptop", "relation": "mine", "pairedAt": 1790000000000}]' > $h/.local/share/nimbus/link/peers.json; chown 1000:1000 $h/.local/share/nimbus/link/peers.json
# the browser, by itself, and something it remembers
b=$h/.local/share/nimbus/hearth-browser; install -d -o 1000 -g 1000 -m 700 $b; python3 /run/test/as.py sam 'correct horse' timeout 90 /usr/lib/hearth-browser/firefox/firefox --headless --profile $b --screenshot /tmp/shot.png about:blank >/dev/null 2>&1
ls $b | tr '\n' ' '; echo "BROWSER-HERE $(grep ^LastVersion $b/compatibility.ini)"; python3 - $b/cookies.sqlite <<'P' || exit 1
import sqlite3, sys
d = sqlite3.connect(sys.argv[1])
d.execute("insert into moz_cookies (originAttributes, name, value, host, path, expiry, lastAccessed, creationTime, isSecure, isHttpOnly, inBrowserElement, sameSite, schemeMap) values ('', 'seen', 'on-debian', 'debian.example', '/', 4102444800000, 1790000000000000, 1790000000000000, 1, 0, 0, 0, 2)"); d.commit()
P
chown -R 1000:1000 $b
sleep 2; theirs $h > $h/.was; all_there $h || exit 1
S
echo "$stick_next")
steps real-deb "$here/install/as.py" "$w/theirs.sh" "$w/next-stick.py" < <(echo ". /run/test/theirs.sh; all_there /var/home/sam || exit 1; $stick_next")
start_it real-first "$pc" real-first "$v" || true; has real-first ALL-OF-SAMS-THERE; has real-first DEBIAN-STEPS-DONE
deb() { start_it "$1" "$pc" "${2:-real-deb}" "$v" || true; has "$1" DEBIAN-STEPS-DONE; has "$1" ALL-OF-SAMS-THERE; }
sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" > "$w/table.before"
