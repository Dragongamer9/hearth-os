#!/usr/bin/env bash
# Steam in both Hearths (the real one, from Valve; never signed in to). On the released Hearth OS on Debian Sam opens Steam the first time and has
# a game, its Proton folder and saves. In the new Hearth the same Steam opens, with nothing to get again; a game saves there. Back on Debian
# Steam opens again, with the games and every save whole. Pat has no Steam on Debian, gets it in the new Hearth, and opens it on Debian.
#   steam-both.sh OUT IMAGE
. "$(dirname "$0")/vm.sh"; . "$(dirname "$0")/vm-move.sh"; . "$(dirname "$0")/real-setup.sh"
pictures() { local loop n d; loop="$(sudo losetup -fPr --show "$pc")"; mkdir -p "$w/look"; if sudo mount -o ro,subvol=home "${loop}p3" "$w/look"; then
    for n in sam pat; do for d in debian-first new debian-again; do sudo cp "$w/look/$n/.steam-seen-$d/steam.png" "$out/hearth-scratch-steam-$n-$d.png" 2>/dev/null || true; done; done; sudo chmod a+r "$out"/hearth-scratch-steam-*.png 2>/dev/null || true; sudo umount "$w/look"; fi; sudo losetup -d "$loop"; }
long() { SECONDS_MOST=2700 MEM=7168 VARS="$v" "$here/run-disk.sh" "$pc" "$w/$1" "$w/$2.steps" || true; said "$1" | grep -aoE 'STEAM[: -].*' | cut -c1-300 || true; }
cat > "$w/steam.sh" <<'S'
bad() { echo "STEAM WRONG: $*"; WRONG=1; }
WRONG=
as() { n="$1"; shift; python3 /run/test/as.py "$n" 'correct horse' "$@"; }
H=$([ -d /var/home/sam ] && [ ! -L /var/home ] && echo /var/home || echo /home)
opens() { # NAME WHICH: from the menu entry that person sees
  local n="$1" o="$H/$1/.steam-seen-$2" e="$H/$1/.local/share/applications/steam.desktop" c; as "$n" mkdir -p "$o"; [ -e "$e" ] || e=/usr/share/applications/steam.desktop
  c="$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "$e" | head -1)"; case "$c" in /*) ;; *) c="$(PATH="$H/$n/.local/bin:/usr/local/bin:/usr/bin:/bin" sh -c "command -v $c")" ;; esac
  echo "STEAM $2 $n: the entry $(readlink -f "$e") starts '$c'"; [ -x "$c" ] || { bad "$2 $n: the menu entry starts nothing: $(cat "$e" 2>&1 | grep ^Exec)"; return; }
  as "$n" env WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 LIBGL_ALWAYS_SOFTWARE=1 LANG=en_US.UTF-8 timeout 1000 labwc -C /nonexistent -s "/bin/sh /run/test/steam-opens.sh $o $c -cef-disable-gpu" > /tmp/labwc-$n.log 2>&1
  grep -q '^SIGN-IN-SHOWN' "$o/steam.said" 2>/dev/null && echo "STEAM-OPENS $2 $n: $(tr '\n' ' ' < "$o/steam.said")" || { bad "$2 $n: its sign-in window didn't come: $(tail -4 "$o/steam.now" 2>/dev/null | tr '\n' '|')"; tail -25 "$o/steam.log" | cut -c1-250; grep -v '^shown *$' "$o/steam.windows" | uniq | tail -12; grep -vE '\]$' "$o/steam.why" | cut -c1-210 | head -150; tail -5 /tmp/labwc-$n.log; }
  if [ -e "$H/$n/.steam/steam/config/loginusers.vdf" ] && grep -Eq '"[0-9]{17}"' "$H/$n/.steam/steam/config/loginusers.vdf"; then bad "an account is here: there must never be one"; fi; }
# a game, its Proton folder and the saves, by their content (Steam's own list of its folders is Steam's to write)
mine() { ( cd "$H/sam/.steam/steam/" && find steamapps userdata -type f ! -name libraryfolders.vdf ! -path '*/shadercache/*' ! -path '*/downloading/*' ! -path '*/temp/*' ! -path 'steamapps/workshop/*' | LC_ALL=C sort | xargs -d '\n' sha256sum ); }
whole() { mine > /run/now; diff "$H/sam/.was-steam" /run/now > /run/diff && echo "STEAM-WHOLE $1: $(wc -l < /run/now) files of games and saves, each the same" || bad "$1: the games or saves aren't the same: $(head -8 /run/diff | tr '\n' '|')"
  grep -q '"path"' "$H/sam/.steam/steam/steamapps/libraryfolders.vdf" && [ -d "$(sed -n 's/.*"path"[^"]*"\([^"]*\)".*/\1/p' "$H/sam/.steam/steam/steamapps/libraryfolders.vdf" | head -1)/steamapps/common/Pretend Game" ] || bad "$1: the folder Steam wrote down hasn't got the game: $(grep path "$H/sam/.steam/steam/steamapps/libraryfolders.vdf")"
  [ "$(readlink -f "$H/sam/.steam/steam")" = "$(readlink -f "$H/sam/.steam/debian-installation")" ] && [ ! -e "$H/sam/.local/share/Steam/steam.sh" ] || bad "$1: a second Steam: $(ls -l "$H/sam/.steam" | tr '\n' '|')"; }
S
f=("$here/install/as.py" "$w/steam.sh" "$here/install/test/steam-opens.sh")
steps steam-first "${f[@]}" "$w/next-stick.py" < <(cat <<'S'
. /run/test/steam.sh; useradd -m -u 1001 -d /var/home/pat pat 2>&1 | head -3; echo 'pat:correct horse' | chpasswd
opens sam debian-first; grep -q ASKED-TO-INSTALL $H/sam/.steam-seen-debian-first/steam.said || echo "STEAM note: Debian's own question before it gets Steam wasn't seen"
s=$H/sam/.steam/steam/; g="$s/steamapps"; x="$g/compatdata/480/pfx/drive_c/users/steamuser"
mkdir -p "$g/common/Pretend Game" "$x/Saved Games/Pretend" "$x/AppData/Roaming/Pretend" $s/userdata/12345/480/remote
printf '"AppState"\n{\n\t"appid"\t\t"480"\n\t"name"\t\t"Pretend Game"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"Pretend Game"\n}\n' > "$g/appmanifest_480.acf"
head -c 60000000 /dev/urandom > "$g/common/Pretend Game/data.pak"; echo 'level 7' > "$x/Saved Games/Pretend/save1"; echo 'loud' > "$x/AppData/Roaming/Pretend/settings.ini"; echo 'cloud save' > $s/userdata/12345/480/remote/save1
ln -sfn ../drive_c "$g/compatdata/480/pfx/c-link"; [ -s "$g/libraryfolders.vdf" ] || printf '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"%s"\n\t}\n}\n' "$(readlink -f $s)" > "$g/libraryfolders.vdf"
chown -R 1000:1000 "$g" $s/userdata; mine > $H/sam/.was-steam; echo "STEAM kept: $(wc -l < $H/sam/.was-steam) files"; whole debian-first; [ -z "$WRONG" ] || exit 1
S
echo "$stick_next")
long as-first steam-first; pictures; has as-first "STEAM-OPENS debian-first sam"; has as-first "STEAM-WHOLE debian-first"; has as-first DEBIAN-STEPS-DONE
PLAN="${PLAN/\"hearth.test=1\"/\"hearth.test=1\", \"hearth.test.live=1\"}"; move_steps       # (with everything else running, as on a PC of somebody's)
from_stick steam-move "$pc" run "$v" || fail "the move"; has steam-move MOVED
steps steam-new "${f[@]}" < <(cat <<'S'
. /run/test/steam.sh; for _ in $(seq 60); do [ -S /run/dbus/system_bus_socket ] && break; sleep 0.5; done
for _ in $(seq 90); do getent hosts repo.steampowered.com >/dev/null 2>&1 && break; sleep 1; done
as sam hearth-steam status | grep -q '"installed": true' && echo "STEAM new: Sam's Steam is there, nothing to get" || bad "Sam's Steam from Debian isn't seen: $(as sam hearth-steam status)"
as sam hearth-steam here; [ -L $H/sam/.local/bin/steam ] || bad "no command steam"
opens sam new; whole new
# a game saves here, and one more save comes
s=$H/sam/.steam/steam; echo 'level 9' > "$s/steamapps/compatdata/480/pfx/drive_c/users/steamuser/Saved Games/Pretend/save1"; echo 'new here' > $s/userdata/12345/480/remote/save2; chown 1000:1000 $s/userdata/12345/480/remote/save2; mine > $H/sam/.was-steam
as pat hearth-steam status | grep -q '"installed": false' || bad "Pat never had a Steam"
as pat hearth-steam get | tail -1; opens pat new; [ -z "$WRONG" ] && echo STEAM-NEW-DONE
S
)
long as-new steam-new; pictures; has as-new "STEAM-OPENS new sam"; has as-new "STEAM-WHOLE new"; has as-new "STEAM-OPENS new pat"; has as-new STEAM-NEW-DONE
steps steam-back "${f[@]}" "$w/theirs.sh" < <(cat <<'S'
. /run/test/steam.sh; opens sam debian-again; whole debian-again; opens pat debian-again
grep -q 'level 9' "$H/sam/.steam/steam/steamapps/compatdata/480/pfx/drive_c/users/steamuser/Saved Games/Pretend/save1" || bad "what was saved in the new Hearth isn't here"
for n in sam pat; do ! grep -q ASKED-TO-INSTALL $H/$n/.steam-seen-debian-again/steam.said || bad "$n was asked to install Steam again"; done
. /run/test/theirs.sh; [ -z "$WRONG" ]
S
)
long as-back steam-back                                          # nobody said "keep": Debian starts by itself
pictures
has as-back DEBIAN-STARTED; has as-back "STEAM-OPENS debian-again sam"; has as-back "STEAM-WHOLE debian-again"; has as-back "STEAM-OPENS debian-again pat"; hasnt as-back "STEAM WRONG"; has as-back DEBIAN-STEPS-DONE
rm -f "$pc" "$w/stick.img" "${w:?}"/*.steps
echo "Steam opens on Debian, in the new Hearth and on Debian again, up to its own sign-in; the game, its Proton folder and every save are the same, what was saved in the new Hearth is there, and a Steam got in the new Hearth opens on Debian too"
