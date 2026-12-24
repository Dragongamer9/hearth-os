#!/usr/bin/env bash
# Send logs after a crash: the kernel crashes once in a virtual PC, and the next start asks whether to send the logs. Nothing goes out
# until "Send logs" is pressed, and what goes says why it crashed. curl and notify-send are pretend ones here: nothing is
# really sent.   64-send-logs.sh OUT
. "$(dirname "$0")/../install/vm.sh"
test_system
export SYSTEM="$w/system.sqfs"
mkdir -p "$w/fake"
cat > "$w/fake/curl" <<'S'
#!/bin/bash
echo "$@" >> /tmp/sent.args
for a in "$@"; do case "$a" in @*) cat "${a#@}" > /tmp/sent.text ;; esac; done
echo '{"code": "TEST-CODE"}'
S
cat > "$w/fake/notify-send" <<'S'
#!/bin/bash
echo "$@" >> /tmp/told; cat /tmp/answer 2>/dev/null || true
S
chmod 755 "$w"/fake/*
steps logs "$w/fake" < <(cat <<'S'
me() { python3 -c 'import os,sys; os.setgroups([]); os.setgid(1000); os.setuid(1000); os.environ.update(HOME="/home/hearth", USER="hearth", PATH="/run/test/fake:/bin", XDG_STATE_HOME="/home/hearth/.local/state"); os.execvp(sys.argv[1], sys.argv[1:])' "$@"; }
wrong() { echo "WRONG: $1"; cat /tmp/told /tmp/sent.args; ls -la /data/system/log /data/system/log/1; exit 1; }
chmod 1777 /tmp; cat /run/hearth/last-start.json
grep -q '"ended":"crash"' /run/hearth/last-start.json || wrong "the crash wasn't seen"
me hearth-send-logs --ask || wrong "asking"
[ "$(grep -c 'stopped unexpectedly' /tmp/told)" = 1 ] || wrong "it didn't ask"
[ ! -e /tmp/sent.args ] || wrong "sent without a press"
me hearth-send-logs --ask; [ "$(grep -c 'stopped unexpectedly' /tmp/told)" = 1 ] || wrong "asked twice about one crash"
f="$(me hearth-send-logs --save)"; [ -s "$f" ] && [ ! -e /tmp/sent.args ] || wrong "--save"
rm -f /home/hearth/.local/state/hearth/crash-asked; echo send > /tmp/answer
me hearth-send-logs --ask; [ -s /tmp/sent.args ] || wrong "pressed, and not sent"
grep -q TEST-CODE /tmp/told || wrong "the code isn't told"
for t in 'How the last start ended' 'the kernel crashed' "The kernel's last words" 'sysrq' "This start's logs" 'hearth-init.log'; do grep -qF "$t" /tmp/sent.text || { grep '=====' /tmp/sent.text; wrong "the logs don't say: $t"; }; done
grep -A3 "last words" /tmp/sent.text | cut -c1-200; echo "$(wc -c < /tmp/sent.text) bytes"
me hearth-send-logs it froze | grep -q 'code: TEST-CODE' && grep -q 'X-Hearth-Note: it froze' /tmp/sent.args || wrong "with a note"
echo LOGS-RIGHT
S
)
DATA_MIB=1024 "$here/disk.sh" "$out" "$w/logs.img" 'good=a' empty 'hearth.test.crash=1 hearth.test.run=/dev/vdb' >/dev/null
"$here/run-disk.sh" "$w/logs.img" "$w/logs" "$w/logs.steps" -m 4096 || fail "sending the logs after a crash"
has logs LOGS-RIGHT; rm -f "$w/logs.img"
echo "after a crash it asks once, sends nothing without a press, and what it sends says why it crashed"
