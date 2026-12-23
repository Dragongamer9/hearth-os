# Sound, inside the started system.
bad=0
ok() { echo "ok: $*"; }
no() { echo "WRONG: $*"; bad=1; }
has() { case "$1" in *"$2"*) return 0 ;; esac; return 1; }
wait_for() { # seconds command...
  local n="$1"; shift
  while [ "$n" -gt 0 ]; do "$@" >/dev/null 2>&1 && return 0; sleep 1; n=$((n - 1)); done; return 1
}
pid_of() { local d; for d in /proc/[0-9]*; do [ "$(cat "$d/comm" 2>/dev/null)" = "$1" ] && { echo "${d#/proc/}"; return 0; }; done; return 1; }
prop() { busctl --system get-property "$@" 2>&1; }
T=/tmp/23-services-sound; mkdir -p $T
. /usr/lib/hearth-test/street.sh
# A start of tests.d/20-services.sh's: its own check (21) is the one that counts.
case "$(cat /proc/cmdline)" in *hearth.test.services=*) echo "left to 21-services-kept"; exit 0 ;; esac

# --- sound: as you, PipeWire takes the card, a sound made for PulseAudio plays, and comes back from what the card plays
cat > $T/sound.sh <<'S'
stop() { for p in "$@"; do kill -TERM "$p" 2>/dev/null || /bin/kill "$p" 2>/dev/null; done; }
export XDG_RUNTIME_DIR="$1/run" HOME="$1/home" PATH=/bin; T="$1"; mkdir -p "$XDG_RUNTIME_DIR" "$HOME"; chmod 700 "$XDG_RUNTIME_DIR"
timeout 140 dbus-daemon --session --nofork --nopidfile --address="unix:path=$XDG_RUNTIME_DIR/bus" >$T/s-bus.log 2>&1 & a=$!
export DBUS_SESSION_BUS_ADDRESS="unix:path=$XDG_RUNTIME_DIR/bus"; sleep 1
timeout 140 pipewire >$T/s-pw.log 2>&1 & b=$!; sleep 1; timeout 140 wireplumber >$T/s-wp.log 2>&1 & c=$!; timeout 140 pipewire-pulse >$T/s-pulse.log 2>&1 & d=$!
n=30; while [ $n -gt 0 ]; do s="$(pactl get-default-sink 2>/dev/null)"; case "$s" in alsa_output*) break ;; esac; sleep 1; n=$((n - 1)); done
echo "output: $s"; wpctl status 2>&1 | head -30 > $T/s-status
# A loud tone, two seconds: a square wave, doubled up from a few samples (16-bit, 48000 a second, one channel).
printf '\000\140\000\140\000\140\000\140\000\140\000\140\000\140\000\140\000\240\000\240\000\240\000\240\000\240\000\240\000\240\000\240' > $T/x
n=0; while [ $n -lt 13 ]; do cat $T/x $T/x > $T/y; mv $T/y $T/x; n=$((n + 1)); done
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0; wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.8; echo "volume: $(wpctl get-volume @DEFAULT_AUDIO_SINK@)"
timeout 40 parecord --raw --rate=48000 --format=s16le --channels=1 -d "$s.monitor" $T/rec.raw >$T/s-rec.log 2>&1 & r=$!; sleep 1
echo "playing: $(ls -la $T/x)"
timeout 20 pacat --playback --raw --rate=48000 --format=s16le --channels=1 $T/x & q=$!; sleep 3; cat /proc/asound/card0/pcm0p/sub0/status /proc/interrupts 2>&1 | head -12 > $T/s-card; pactl list short sink-inputs >> $T/s-card 2>&1; timeout 5 pw-top -b -n 2 >> $T/s-card 2>&1; wait $q; echo "played ($?)"; sleep 1; stop $r
echo "recorded: $(tr -d '\000' < $T/rec.raw | wc -c)"
stop $d $c $b $a
S
rm -rf /tmp/sound-check; mkdir /tmp/sound-check; chown hearth:hearth /tmp/sound-check
if [ -r /dev/snd/controlC0 ]; then
  for f in /dev/snd/*; do [ -c "$f" ] && chgrp audio "$f" && chmod 660 "$f"; done   # signing in does this (the check runs before anyone signed in)
  timeout 150 hearth-sys run hearth none -- /bin/sh $T/sound.sh /tmp/sound-check > $T/said 2>&1; s="$(cat $T/said)"
  has "$s" "output: alsa_output" && ok "sound: PipeWire took the sound card (${s%%recorded*})" || no "sound: $s · $(cat /tmp/sound-check/s-*.log | tail -8) $(cat /tmp/sound-check/s-status)"
  r="${s##*recorded: }"; [ "${r%%[!0-9]*}" -gt 60000 ] 2>/dev/null && ok "sound: a PulseAudio app's sound played and was recorded back (${r%%[!0-9]*} loud bytes)" || no "sound: nothing came back ($r) · $(cat /tmp/sound-check/s-rec.log) · $(tail -4 /tmp/sound-check/s-pulse.log) · $(tail -6 /tmp/sound-check/s-pw.log) · $(tail -4 /tmp/sound-check/s-wp.log) · $(cat /tmp/sound-check/s-card)"
else no "sound: there's no sound card here"; fi

[ $bad = 0 ] && echo "all right"
exit $bad
