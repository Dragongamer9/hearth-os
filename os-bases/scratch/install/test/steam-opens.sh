#!/bin/sh
# Starts Steam the way a person does and waits for its own sign-in window: never signed in to. Runs as the person, in a desktop without a screen
# (labwc), on either system; it writes in OUT.   steam-opens.sh OUT COMMAND...
o="$1"; shift; rm -f "$o"/steam.*; export GDK_BACKEND=x11
names() { if [ -x /usr/share/hearth/checks.d/games/xnames ]; then /usr/share/hearth/checks.d/games/xnames; 
  else xwininfo -root -tree > "$o/steam.tree" 2>&1 || return 1; sed -n 's/^ *\(0x[0-9a-f]*\) "\(.*\)": (.*/\1 \2/p' "$o/steam.tree" | while read -r i n; do xwininfo -id "$i" 2>/dev/null | grep -q IsViewable && echo "shown $n"; done; true; fi; }
s=0; while [ $s -lt 20 ] && ! names >/dev/null 2>&1; do sleep 1; s=$((s+1)); done
# (its own list of what it starts: only what was started here is ever closed)
"$@" > "$o/steam.log" 2>&1 & p=$!
s=0; while [ $s -lt 150 ] && { kill -0 $p 2>/dev/null || [ $s -lt 3 ]; }; do
  sleep 5; s=$((s+1)); names > "$o/steam.now" 2>&1; { echo "-- $((s*5)) s"; cat "$o/steam.now"; } >> "$o/steam.windows"
  # Debian's own question before it gets Steam the first time ("Install" isn't the button that has the focus)
  if grep -q 'Steam installer' "$o/steam.now"; then i="$(xdotool search --name 'Steam installer' | tail -1)"; echo "ASKED-TO-INSTALL" >> "$o/steam.said"; xdotool windowfocus "$i" 2>/dev/null; sleep 1; xdotool key Tab; sleep 1; xdotool key Return; fi
  if grep -q 'Sign in to Steam' "$o/steam.now"; then sleep 20; echo "SIGN-IN-SHOWN after $((s*5)) s" >> "$o/steam.said"; break; fi
done
[ -s "$o/steam.said" ] && grep -q SIGN-IN "$o/steam.said" || { ps -u "$(id -u)" -o pid,etimes,stat,wchan:20,args --forest | cut -c1-200; ls -la "$HOME/.steam/" "$HOME/.steam/steam/" "$HOME/.steam/steam/logs"; tail -n 40 "$HOME"/.steam/steam/logs/*.txt; } > "$o/steam.why" 2>&1
grim "$o/steam.png" 2>/dev/null || true
cat "$HOME/.steam/steam.pid" > "$o/steam.pid" 2>/dev/null
"$@" -shutdown >/dev/null 2>&1; s=0; while [ $s -lt 40 ] && kill -0 "$(cat "$o/steam.pid" 2>/dev/null || echo 0)" 2>/dev/null; do sleep 1; s=$((s+1)); done
[ $s -lt 40 ] && echo "STEAM-CLOSED" >> "$o/steam.said"
kill $p 2>/dev/null; labwc --exit
