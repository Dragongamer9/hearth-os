#!/usr/bin/env bash
# The whole move with the Hearth OS on Debian people have (its released image, put on by its own installer engine), not a stand-in: a person with
# a password, settings, a saved password, an app from a Flatpak repository, a Wi-Fi network and a Steam library; this Hearth beside it; there
# and back three times, everything compared each time; and Debian as it was at the end.   real-debian.sh OUT IMAGE
. "$(dirname "$0")/vm.sh"; . "$(dirname "$0")/vm-move.sh"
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
for u in display-manager sddm hearth-greetd greetd nimbus-autologin; do sudo ln -sfn /dev/null "$dep/etc/systemd/system/$u.service"; done
sync; sudo umount "$m"; sudo losetup -d "$loop"
SYSTEM="$w/system.sqfs" "$here/disk.sh" "$out" "$w/stick.img" 'good=a' empty 'hearth.stick=1 hearth.test.run=/dev/vdb loglevel=4'
read -r s_first s_size s_id < <(sfdisk -J "$w/stick.img" | python3 -c 'import json,sys; p=next(p for p in json.load(sys.stdin)["partitiontable"]["partitions"] if p["name"]=="HEARTH-ESP"); print(p["start"], p["size"], p["uuid"])')
stick_next="python3 /run/test/next-stick.py $s_id $s_first $s_size"; cp "$here/install/test/next-stick.py" "$w/"
# ---- used by Sam; and what's compared from then on
cat > "$w/theirs.sh" <<'S'
# (what Sam has, by its content; `home` is where it is) theirs HOME
theirs() { ( cd "$1" && find . -type f \( -path './Documents/*' -o -path './.config/*' -o -path './.local/share/nimbus/*' -o -path './.local/share/Steam/*' -o -path './.var/*' \) ! -path '*/pulse/*' ! -path '*/dconf/*' ! -path '*/hearth-ci/*' ! -name '*.log' ! -name 'cookie' | sort | while read -r f; do sha256sum "$f"; stat -c '%n %u:%g:%a' "$f"; done ) | sha256sum; }
all_there() { # HOME: their files, the saved password, the app
  [ "$(theirs "$1")" = "$(cat "$1/.was")" ] || { echo "NOT RIGHT: something of theirs changed"; return 1; }
  s="$(python3 /run/test/as.py sam 'correct horse' secret-tool lookup app test)"; [ "$s" = 'a saved word' ] || { echo "NOT RIGHT: the saved password is '$s'"; return 1; }
  a="$(python3 /run/test/as.py sam 'correct horse' flatpak run fun.hearthos.Test 2>&1)"; case "$a" in *THE-APP-RUNS*) ;; *) echo "NOT RIGHT: the app says '$a'"; return 1 ;; esac
  echo ALL-OF-SAMS-THERE; }
S
steps real-first "$here/install/as.py" "$w/theirs.sh" "$w/flatpak-repo" "$w/next-stick.py" < <(cat <<'S'
. /run/test/theirs.sh; h=/var/home/sam; g="$h/.local/share/Steam/steamapps/common/Pretend"
mkdir -p $h/Documents "$g" $h/.config/nimbus; echo 'Dear Mom' > $h/Documents/letter; head -c 200000000 /dev/urandom > "$g/data"; echo '{"mine": 1}' > $h/.config/nimbus/mine.json; ln -sfn $h/Documents $h/Papers; chown -R 1000:1000 $h
nmcli connection add type wifi con-name Home ssid Home wifi-sec.key-mgmt wpa-psk wifi-sec.psk 'not a real one' >/dev/null || exit 1
flatpak --system remote-add --if-not-exists --no-gpg-verify test file:///run/test/flatpak-repo && flatpak --system install -y --noninteractive test fun.hearthos.Test || exit 1
printf 'a saved word' | python3 /run/test/as.py sam 'correct horse' secret-tool store --label=Test app test || exit 1
sleep 2; theirs $h > $h/.was; all_there $h || exit 1
S
echo "$stick_next")
steps real-deb "$here/install/as.py" "$w/theirs.sh" "$w/next-stick.py" < <(echo ". /run/test/theirs.sh; all_there /var/home/sam || exit 1; $stick_next")
start_it real-first "$pc" real-first "$v" || true; has real-first ALL-OF-SAMS-THERE; has real-first DEBIAN-STEPS-DONE
deb() { start_it "$1" "$pc" "${2:-real-deb}" "$v" || true; has "$1" DEBIAN-STEPS-DONE; has "$1" ALL-OF-SAMS-THERE; }
sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" > "$w/table.before"
# ---- the move
move_steps
steps real-new "$here/install/as.py" "$w/theirs.sh" "$here/install/test/signin.py" < <(cat <<'S'
. /run/test/theirs.sh; hearth-move status; [ "$(cat /proc/sys/kernel/hostname)" = sams-tower ] && [ "$(readlink /etc/localtime)" = ../usr/share/zoneinfo/Europe/Berlin ] || { echo "NOT RIGHT: its name or time zone"; exit 1; }
python3 /run/test/signin.py sam 'correct horse' | grep -q '^LET-IN' || { echo "NOT RIGHT: the password"; exit 1; }
grep -rq 'ssid=Home' /etc/NetworkManager/system-connections || { echo "NOT RIGHT: the network"; exit 1; }
for _ in $(seq 60); do [ -S /run/dbus/system_bus_socket ] && break; sleep 0.5; done
all_there /home/sam
S
)
for n in 1 2 3; do
  from_stick "real-move$n" "$pc" run "$v" || fail "the move ($n)"; has "real-move$n" MOVED
  start_it "real-new$n" "$pc" real-new "$v" || fail "this Hearth beside the real Debian ($n)"; has "real-new$n" ALL-OF-SAMS-THERE
  deb "real-deb$n"                                             # nobody said "keep"
  from_stick "real-undo$n" "$pc" undo "$v" || fail "undoing ($n)"; has "real-undo$n" UNDONE
  sfdisk -d "$pc" | grep -v '^device' | sed "s#$pc##" | diff "$w/table.before" - || fail "the partitions aren't what they were ($n)"
  deb "real-end$n"
done
rm -f "$pc" "$w/stick.img" "${w:?}"/*.steps
echo "beside the released Hearth OS on Debian and back three times: Sam's files, settings, saved password, sign-in password, network and Flatpak app the same in both, each time; Debian started by itself after each step and has its whole drive back"
