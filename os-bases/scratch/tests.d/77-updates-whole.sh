#!/usr/bin/env bash
# A PC of somebody's own, installed by the installer, goes from an older Hearth to a newer one and back, the way a real one does: from
# the Store's list on hearthos.fun, made by publish/publish.py. Over a line that cuts off, stands still and gives errors; with the power
# going in the middle of the download; to a system that can't start; without room. Everything of theirs is looked at after every step: their
# files, settings, apps, Wi-Fi, how they sign in.   77-updates-whole.sh OUT
# (hearthos.fun is a server on this machine with a certificate made here; nothing is published, and no real key is near this.)
. "$(dirname "$0")/../install/vm.sh"
# (the older one is packed with xz, as every Hearth from scratch was until Dec 26, 2026; the newer one as they are now)
TEST_PACK="-comp xz" test_system; . "$here/pack.sh"
older="$w/system.sqfs"; base=(mksquashfs "$out/root")
more=(-all-root "${squash[@]}" -noappend -quiet -p "usr/share/hearth/store/catalog-key.pub f 644 0 0 cat $w/key.pub")
# The newer system: it says so, brings a system account and a setting of its own, and another standard for something the person changed.
cp "$out/root/etc/passwd" "$w/passwd" 2>/dev/null || sudo cp "$out/root/etc/passwd" "$w/passwd"; echo 'newservice:x:490:490:New:/:/bin/false' >> "$w/passwd"
rm -f "$w/newer.sqfs"
"${base[@]}" "$w/newer.sqfs" "${more[@]}" -p "usr/share/hearth/which f 644 0 0 echo newer" -p "etc/passwd f 644 0 0 cat $w/passwd" -p "etc/new-setting f 644 0 0 echo new" -p "etc/motd f 644 0 0 echo newer-standard" \
  -wildcards -e usr/share/hearth/store/catalog-key.pub -e etc/passwd -e etc/motd -e 'usr/share/hearth/layers/*'
packed_as() { od -An -tu2 -j20 -N2 "$1" | tr -d " "; }     # (4: xz, 6: zstd)
[ "$(packed_as "$older") $(packed_as "$w/newer.sqfs")" = "4 6" ] || fail "this has to go from a system packed with xz to one packed with zstd, and back"
# One that can't start: its first program ends at once.
rm -rf "${w:?}/part" "${w:?}/dead.sqfs"; mkdir -p "$w/part"/{proc,sys,dev,run,etc,usr,home,data,tmp,boot/efi}; printf 'int main(void){return 1;}' > "$w/bad.c"; musl-gcc -static -o "$w/part/init" "$w/bad.c"
head -c 30000000 /dev/urandom > "$w/part/usr/filler"; mksquashfs "$w/part" "$w/dead.sqfs" -all-root -noappend -quiet
rm -rf "${w:?}/part"; mkdir -p "$w/part/usr/share/hearth"; echo two > "$w/part/usr/share/hearth/test-part"; layer test-part 2 "$w/part"

# ---- the pretend hearthos.fun
web="$w/web"; rm -rf "${web:?}"; mkdir -p "$web/store" "$web/f"
url=https://hearthos.fun/f
make() { python3 "$here/publish/publish.py" "$@" || fail "publish.py $1"; }
PIECE_MB=400 make system 2 "$w/newer.sqfs" "$out/bzImage" "$( [ -f "$out/ucode.img" ] && echo "$out/ucode.img" || echo - )" $url/newer "$web/f/newer" "It's newer"
make system 3 "$w/dead.sqfs" "$out/bzImage" - $url/dead "$web/f/dead"; make part test-part 2 "$w/store/test-part-2.sqfs" $url/part "$web/f/part"
list() { # NAME ENTRY...: a signed list
  echo '{"serial": 1, "apps": [{"id": "a", "name": "A"}]}' > "$web/store/$1"; make add "$web/store/$1" "${@:2}"
  python3 "$here/../../tools/store-check.py" "$web/store/$1" || fail "the list $1 isn't one that may be published"
  openssl pkeyutl -sign -inkey "$w/key.pem" -rawin -in "$web/store/$1" | xxd -p -c 200 > "$web/store/$1.sig"
}
list catalog.json "$web/f/newer/entry.json" "$web/f/part/entry.json"; list dead.json "$web/f/dead/entry.json"
sed 's#/f/newer/#/f/gone/#g' "$web/f/newer/entry.json" > "$w/gone-entry.json"; list gone.json "$w/gone-entry.json"
last="$(basename "$(ls "$web"/f/newer/system.sqfs.* | tail -1)")"
cat > "$web/trouble.json" <<J
{"/store/catalog.json": ["fine"], "/f/newer/system.sqfs.1": ["slow", "cut", "503", "still", "norange", "cut", "cut"], "/f/newer/$last": ["503", "cut", "cut"], "/f/newer/linux.efi": ["cut"]}
J
. "$here/install/vm-web.sh"; web_up "$web" hearthos.fun
curl -fsS --cacert "$w/ca.pem" --resolve hearthos.fun:443:127.0.0.1 https://hearthos.fun/store/catalog.json.sig >/dev/null || fail "the pretend hearthos.fun doesn't answer"

# ---- installed by the installer, for Sam
SYSTEM="$older" SYSTEM_VERSION=1 "$here/disk.sh" "$out" "$w/usb.img" 'good=a' good 'hearth.test.run=/dev/vdb loglevel=4'
rm -f "$w/own.img" "$w/own.vars"; truncate -s 64G "$w/own.img"
steps put < <(echo 'hearth-install run < /run/test/plan.json || exit 1')
printf '{"mode":"whole","disk":"/dev/vdc","id":"|TARGET|%s","user":{"name":"sam","full":"Sam Smith","password":"correct horse"},"hostname":"sams-pc","timezone":"America/Chicago","keyboard":{"layout":"de"},"signin":"start","look":{"name":"glass","mode":"dark"},"kargs":["console=ttyS0","hearth.test=1","hearth.test.run=/dev/vdb"]}\n' $((64 * 2097152)) > "$w/put.d/plan.json"; pack put
VARS="$w/own.vars" "$here/run-disk.sh" "$w/usb.img" "$w/put" "" -drive "file=$w/put.steps,format=raw,if=virtio,readonly=on" -drive "file=$w/own.img,format=raw,if=none,id=t,discard=unmap" -device virtio-blk-pci,drive=t,serial=TARGET,addr=0x1c || fail "installing"
rm -f "$w/usb.img"
for s in a b; do mtype -i "$w/own.img@@1M" ::/hearth/$s/cmdline | tr -d '\n' > "$w/line"; echo ' ip=dhcp loglevel=4' >> "$w/line"; mcopy -o -i "$w/own.img@@1M" "$w/line" ::/hearth/$s/cmdline; done

# ---- everything of theirs, looked at after every step
steps use "$w/ca.pem" "$web/store/dead.json" "$web/store/dead.json.sig" "$web/store/gone.json" "$web/store/gone.json.sig" < <(cat <<'S'
h=/home/sam; n="$(cat $h/.step 2>/dev/null || echo 0)"; export CURL_CA_BUNDLE=/run/test/ca.pem
which="$(cat /usr/share/hearth/which 2>/dev/null || echo older)"
echo "STEP $n: the $which system"; hearth-update status
next() { echo $((n + 1)) > $h/.step; sync; exit 10; }
wrong() { echo "NOT RIGHT at step $n: $*"; exit 1; }
# Flatpak's setup (services: flatpak.service) starts beside these steps, or not at all: once they begin, nothing more is started. Waited for, so
# what it makes is whole when it's looked at.
settled() { for _ in $(seq 90); do pgrep -f hearth-flatpak-setup >/dev/null || return 0; sleep 1; done; wrong "Flatpak's setup never ended"; }
theirs() {
  settled
  ( cd / && find home/sam usr/local opt var/lib/flatpak etc/NetworkManager/system-connections -type f ! -name .step 2>/dev/null | sort | while read -r f; do sha256sum "/$f"; stat -c '%n %U:%G:%a' "/$f"; done
    for f in etc/hostname etc/hosts etc/timezone etc/default/keyboard etc/hearth/signin.json etc/motd etc/my-own; do sha256sum "/$f"; stat -c '%n %U:%G:%a' "/$f"; done
    readlink /etc/localtime; grep '^sam:' /etc/passwd /etc/shadow; grep sam /etc/group; cat /run/machine-id; stat -c '%n %U:%G:%a' /home/sam /etc/shadow )
}
# The first time it ran it made two files that weren't there: an empty .changed, and a config with Flathub in it and nothing else. Exactly these, new,
# are Hearth's; from then on they're looked at like everything else of theirs. Flathub's public key, which Flatpak keeps beside that config, may be
# there with them (run 52799901510): new, root's, and not empty.
made() {
  f=/var/lib/flatpak; grep -q " /$f/repo/config\$\| $f/repo/config\$" /home/.theirs && return; [ -e $f/repo/config ] || return 0
  diff /home/.theirs /run/now | grep '^[<>]' | sed -E 's/^> [0-9a-f]{64}  /> sum /' > /run/made
  k=$f/repo/flathub.trustedkeys.gpg; if [ -s $k ]; then printf '> sum %s\n> %s root:root:644\n' $k $k; fi > /run/key
  { printf '> sum %s\n> %s root:root:644\n' $f/.changed $f/.changed $f/repo/config $f/repo/config; cat /run/key; } | diff - /run/made || wrong "more than Flatpak's own new files changed"
  [ ! -s $f/.changed ] && [ "$(grep '^\[' $f/repo/config | tr '\n' ' ')" = '[core] [remote "flathub"] ' ] && grep -qx 'url=https://dl.flathub.org/repo/' $f/repo/config || { cat $f/repo/config; wrong "what Flatpak's setup made isn't what it makes"; }
  cp /run/now /home/.theirs; echo "FLATPAK-MADE-ITS-FILES at step $n"
}
same() { theirs > /run/now; made; diff /home/.theirs /run/now || wrong "something of theirs changed"; su_ok; echo "ALL-THEIRS-KEPT at step $n ($(wc -l < /run/now) things)"; }
su_ok() { [ "$(grep -c '^sam:\$6\$' /etc/shadow)" = 1 ] && [ "$(/usr/local/bin/my-program)" = "it runs" ] && [ "$($h/.local/share/hearth/parts/my-app/app)" = "my app runs" ] || wrong "their sign-in or their programs"; }
system() { [ "$which" = "$1" ] || wrong "this is the $which system, not the $1 one"; }
untouched() { [ "$(hearth-update status --json | jq -r '[.running.entry, .main.entry, (.waiting.entry // "nothing")] | join(" ")')" = "$1" ] || { hearth-update status --json; wrong "what starts next changed"; }; }
# What's free on the drive and what Hearth itself keeps aside there (2 GB, hearth-diskguard, set aside or given back once at every start).
kept=/var/lib/hearth/space-reserve
space() { echo "ROOM at step $n, $1: $(df -Pm /data | tail -1 | { read -r _ s u a _; echo "$a of $s MB free"; }), kept aside: $(du -m $kept 2>/dev/null | cut -f1 || true) MB, hearth-diskguard running: $(pgrep -f hearth-diskguard | wc -l)"; }
guarded() { for _ in $(seq 40); do [ -e $kept ] && ! pgrep -f "hearth-diskguard boot" >/dev/null && return; sleep 1; done; space "after 40 s"; wrong "nothing was kept aside on a drive with plenty of room"; }
fill() { f="$(df -Pk /data | tail -1 | { read -r _ _ _ a _; echo $a; })"; fallocate -l $(( (f - $1) * 1024 )) /data/filler || dd if=/dev/zero of=/data/filler bs=1M count=$(( (f - $1) / 1024 )) 2>/dev/null; }
case "$n" in
  0) system older
     if [ ! -f /home/.theirs ]; then
       grep -q hearthos.fun /etc/hosts || echo '10.0.2.2 hearthos.fun' >> /etc/hosts
       mkdir -p $h/Documents "$h/.config/app" $h/.local/share/hearth/parts/my-app /usr/local/bin /opt/thing /var/lib/flatpak/app/x /etc/NetworkManager/system-connections
       echo 'Dear Mom' > $h/Documents/letter.txt; head -c 3000000 /dev/urandom > "$h/Documents/a photo.jpg"; echo '{"volume": 40}' > $h/.config/app/settings.json
       printf '#!/bin/sh\necho my app runs\n' > $h/.local/share/hearth/parts/my-app/app; printf '#!/bin/sh\necho it runs\n' > /usr/local/bin/my-program; chmod 755 $h/.local/share/hearth/parts/my-app/app /usr/local/bin/my-program
       echo data > /opt/thing/file; echo ref > /var/lib/flatpak/app/x/ref; printf '[connection]\nid=Home\n' > /etc/NetworkManager/system-connections/Home.nmconnection; chmod 600 /etc/NetworkManager/system-connections/Home.nmconnection
       echo mine > /etc/motd; echo mine > /etc/my-own; chown -R sam:sam $h; theirs > /home/.theirs; sync
     fi
     same; hearth-update updates | tail -1 > /run/up; cat /run/up; [ "$(jq -r '.[0] | [.id, .version, .here, .newer] | join(" ")' /run/up)" = "system 2 1 true" ] || wrong "what the Store has"
     hearth-update install system || exit 1; untouched "a a b"; [ -z "$(ls /data/system/get 2>/dev/null)" ] || wrong "the download is left lying about"; next ;;
  1) system newer; same; [ "$(cat /etc/new-setting)" = new ] && grep -q '^newservice:' /etc/passwd || wrong "what the newer system brings isn't there"
     [ "$(hearth-update updates | tail -1 | jq -r '.[0] | [.here, .newer] | join(" ")')" = "2 false" ] || wrong "it offers itself again"
     hearth-update back || exit 1; next ;;
  2) system older; same; [ -e /etc/new-setting ] && wrong "the newer system's setting stayed"
     hearth-update install system --list /run/test/dead.json || exit 1; next ;;
  3) system older; same; [ "$(hearth-update status --json | jq -r .failed)" = b ] || wrong "it doesn't say that the update failed"
     # no room for the download; then none on the start-up partition; then a file that isn't there: said, and nothing changed
     # (after a start: Hearth gives its 2 GB back when it finds the drive full, and that made room in the middle of this once: run 51992279194)
     guarded; space "at the start"; rm -f $kept; fill 700000; space "filled"
     hearth-update install system > /run/said && { space "after"; cat /run/said; wrong "it was put in though there was no room"; }; cat /run/said; grep -q "there isn't room for the new system" /run/said || wrong "no room isn't said"; echo NO-ROOM-SAID; untouched "a a nothing"
     hearth-update install test-part > /run/said || { cat /run/said; wrong "something small still fits"; }; hearth-update cancel; rm -f /data/filler; sync
     dd if=/dev/zero of=/boot/efi/filler bs=1M 2>/dev/null; hearth-update install system --list /run/test/dead.json > /run/said && exit 1; tail -2 /run/said; echo NO-ROOM-TO-START-FROM-SAID; untouched "a a nothing"; rm -f /boot/efi/filler; sync
     hearth-update install system --list /run/test/gone.json > /run/said && exit 1; tail -2 /run/said; grep -q "the server doesn't have it" /run/said || wrong "a missing file isn't said"; echo MISSING-FILE-SAID; untouched "a a nothing"
     CURL_CA_BUNDLE=/etc/ssl/certs/ca-certificates.crt hearth-update install system > /run/said && exit 1; tail -1 /run/said; echo WRONG-CERTIFICATE-REFUSED; untouched "a a nothing"
     next ;;
  4) # a drive that's nearly full: it only fits with the 2 GB Hearth keeps aside, and gets them
     system older; same; guarded; fill 700000; space "filled, a small drive"; hearth-update install system test-part > /run/said || { cat /run/said; space "after"; wrong "the 2 GB kept aside didn't make room"; }
     grep "make room for" /run/said || wrong "it doesn't say where the room came from"; [ ! -e $kept ] || wrong "they're still there"; echo KEPT-ASIDE-GAVE-WAY; space "after"; rm -f /data/filler; sync; next ;;
  5) system newer; same; [ "$(cat /usr/share/hearth/test-part)" = two ] || wrong "the part isn't on top of the newer system"
     [ "$(hearth-update status --json | jq -r '.running | [.slot, .parts[0].id] | join(" ")')" = "b test-part" ] || wrong "what's running"; hearth-update back || exit 1; next ;;
  6) system older; same; echo ALL-STEPS-DONE ;;
esac
S
)
# (the first time, the power goes in the middle of the download)
: > "$w/use-cut"; VARS="$w/own.vars" "$here/run-disk.sh" "$w/own.img" "$w/use-cut" "$w/use.steps" & run=$!
for _ in $(seq 4000); do grep -aqE 'Getting Hearth OS 2: [56][0-9][0-9] of' "$w/use-cut" && break; kill -0 $run 2>/dev/null || break; sleep 0.05; done
grep -aqE 'Getting Hearth OS 2: [56][0-9][0-9] of' "$w/use-cut" || { tr -d '\r' < "$w/use-cut" > "$w/use-cut.txt"; fail "the download never got to 500 MB"; }
p=$(pgrep -f "qemu-system-x86_64.*file=$w/own.img") || fail "couldn't find the virtual PC to cut its power"
# shellcheck disable=SC2086
kill -9 $p; wait $run || true; for q in $p; do for _ in $(seq 400); do [ -e "/proc/$q" ] || break; sleep 0.05; done; done
cuts=$(wc -l < "$w/web.log")
SECONDS_MOST=2400 VARS="$w/own.vars" "$here/run-disk.sh" "$w/own.img" "$w/use" "$w/use.steps" || fail "going from an older Hearth to a newer one and back"
for t in 'ALL-THEIRS-KEPT at step 1 ' 'ALL-THEIRS-KEPT at step 2 ' 'ALL-THEIRS-KEPT at step 3 ' 'ALL-THEIRS-KEPT at step 5 ' 'ALL-THEIRS-KEPT at step 6 ' NO-ROOM-SAID NO-ROOM-TO-START-FROM-SAID MISSING-FILE-SAID WRONG-CERTIFICATE-REFUSED KEPT-ASIDE-GAVE-WAY ALL-STEPS-DONE \
  'the update in slot b started fine' "the update in slot b didn't start: back to slot a" 'UPDATE-FELL-BACK'; do has use "$t"; done
echo "--- what the server saw"; sort "$w/web.log" | uniq -c | sort -rn | head -40
# it went on from where the power went, and after each cut, instead of from the beginning
awk -v from="$cuts" 'NR > from && $1 ~ /system.sqfs.1$/ && $2 > 0 {ok=1} END {exit !ok}' "$w/web.log" || fail "after the power cut the download began again from nothing"
grep -q 'system.sqfs.1 .* still' "$w/web.log" && grep -q 'system.sqfs.1 .* norange' "$w/web.log" && grep -q 'system.sqfs.1 .* cut' "$w/web.log" || fail "the bad line wasn't as bad as meant"
rm -rf "${w:?}"/*.img "${w:?}"/*.steps "${web:?}" "${w:?}"/{newer,dead}.sqfs
echo "from an older Hearth to a newer one and back, twice, from the Store's list over a line with $(grep -cvE ' fine$' "$w/web.log") troubles and a power cut in the download; a system that can't start fell back; no room, a missing file and a wrong certificate said, with nothing changed; $(said use | grep -ao 'ALL-THEIRS-KEPT.*' | tail -1 | tr -dc '0-9 ' | awk '{print $2}') things of theirs the same after every step"
