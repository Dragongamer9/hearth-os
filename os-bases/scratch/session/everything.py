"""Everything in one system (tests.d/80-everything.sh): Hearth installed from its stick by keyboard, started from its own drive, and signed
in to (drive_install.py), is used: Mantel on Firebox, the network, sound, Settings, Files, the Store and other apps, Steam's part, Game
Mode asked for and back. Then how big it is and how much memory it takes with nobody touching it."""
import re
import subprocess
import time

from pc import check, fails, say

APPS = [('hearth-settings-app', 'settings', 'Personalization', 'System'), ('hearth-files-app', 'files', 'Documents', 'Downloads'), ('hearth-store-app', 'store', 'Store', 'Updates'),
        ('hearth-task-manager', 'task-manager', 'CPU', 'Memory'), ('hearth-terminal', 'terminal', '', ''), ('hearth-text', 'text', '', ''), ('hearth-calculator', 'calculator', '', ''),
        ('hearth-notes-app', 'notes', '', ''), ('hearth-browser', 'browser', '', '')]


def use(pc, me, size):
    def as_me(cmd):
        e = 'export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus HOME=/home/%s; e=/proc/$(pgrep -u %s -x quickshell | head -1)/environ; for v in PATH WAYLAND_DISPLAY DISPLAY NIMBUS_SHARE XDG_CURRENT_DESKTOP XDG_DATA_DIRS LANG; do x=$(tr "\\0" "\\n" < $e | grep "^$v="); [ -z "$x" ] || export "$x"; done; ' % (me, me)
        # (never for ever: a program that hangs would keep the test's only shell)
        return "timeout -k 3 50 su -s /bin/sh -c '%s' %s" % ((e + cmd).replace("'", "'\\''"), me)

    def shot(name):
        return pc.picture('hearth-scratch-all-' + name)

    def used():
        t = pc.run('free -m')[0]
        m = re.search(r'Mem: +(\d+) +(\d+) +(\d+) +(\d+) +(\d+) +(\d+)', t)
        return int(m[1]) - int(m[6]) if m else 0

    def cpu(seconds):
        """How busy the whole PC is, in percent."""
        t = pc.run('head -1 /proc/stat; sleep %d; head -1 /proc/stat' % seconds, seconds + 30)[0]
        a, b = [[int(x) for x in l.split()[1:9]] for l in t.split('\n') if l.startswith('cpu ')][:2]
        d = [y - x for x, y in zip(a, b)]
        return 100 * (1 - (d[3] + d[4]) / max(sum(d), 1))

    pc.run('stty cols 200; export TERM=dumb')
    who = pc.run('ps -eo user=,comm=')[0]
    check('Mantel is on Firebox, both the person\'s', re.search(r'^%s +firebox' % me, who, re.M) and re.search(r'^%s +quickshell' % me, who, re.M), pc.run('cat /run/user/1000/firebox-fallback; tail -5 /home/%s/.local/share/nimbus/session.log' % me)[0])
    shot('1-desktop')

    # Mantel's questions to somebody new are closed as a person would
    end = time.time() + 80
    while time.time() < end:
        pc.picture('all-look')
        if pc.shows('Pick your browser', 'nearly full'):
            shot('1-question')
            pc.key('esc')
            time.sleep(2)
            break
        time.sleep(5)

    # ---- at rest
    time.sleep(40)
    ram, busy = used(), cpu(20)
    ps = pc.run('for p in /proc/[0-9]*; do s=$(sed -n "s/^Pss: *\\([0-9]*\\) kB/\\1/p" $p/smaps_rollup 2>/dev/null); [ -n "$s" ] && echo "$s $(tr "\\0" " " < $p/cmdline | cut -c1-70)"; done | sort -rn | head -25', 90)[0]
    say('MEMORY AT REST: %d MB on the desktop with nothing open; the processor %.1f %% busy (the virtual card is drawn by the processor)' % (ram, busy))
    print('\n'.join('  %6.1f MB %s' % (int(l.split()[0]) / 1024, l.split(' ', 1)[1]) for l in ps.split('\n') if l[:1].isdigit()), flush=True)
    check('nothing open takes less than 2.5 GB', 0 < ram < 2500, ram)
    say('SIZE: the system %s MB as it is on the disk; the drive: %s' % (size, ' '.join(pc.run('df -m /data | tail -1; du -sm /data 2>/dev/null | tail -1')[0].split())))

    # ---- the dock, the network's icon, Settings' first page: as on any other Hearth PC
    t = pc.run(as_me('python3 /usr/share/nimbus/desktop/shell/hearth-desk state 2>/dev/null || cat ~/.config/nimbus/desk.json'))[0]
    check('somebody new has apps on their dock', all('hearth-' + a in t for a in ('files', 'browser', 'store', 'settings')), t[:300])
    t = pc.run(as_me('nmcli --colors no -t -f TYPE,STATE device'))[0]
    say('network devices: ' + ' '.join(t.split()))
    pc.run('for a in hearth-files hearth-browser hearth-store hearth-settings hearth-terminal hearth-text; do f=/usr/share/applications/$a.desktop; [ -f $f ] || { echo "$a: no entry"; continue; }; i=$(sed -n "s/^Icon=//p" $f | head -1); case "$i" in /*) [ -f "$i" ] || echo "$a: no picture $i";; *) [ -n "$(find /usr/share/icons /usr/share/pixmaps -name "$i.*" 2>/dev/null | head -1)" ] || echo "$a: no picture $i";; esac; done > /tmp/icons')
    t = pc.run('cat /tmp/icons')[0]
    check('each of them has its own picture', t.strip() == '', t)
    pc.key('meta_l-ret')
    check('Win+Enter opens Hearth Terminal, not a plain one', pc.until('pgrep -u %s -f hearth-terminal' % me, 12) and pc.run('pgrep -u %s -x foot' % me)[1] != 0, pc.run('ps -u %s -o args= | cut -c1-90 | tail -12' % me)[0])
    time.sleep(6)
    shot('1-terminal-key')
    pc.run('pkill -u %s -f hearth-terminal; pkill -u %s -x foot' % (me, me))

    check('nothing on a new person\'s desktop says something failed', not pc.shows('Couldn\'t', 'isn\'t running'), pc.words[:400])

    # ---- every service came up, and nothing keeps falling over
    t = pc.run('for f in /etc/hearth/services/*.service; do n=$(basename $f .service); echo "$n $(systemctl is-active $n 2>/dev/null)"; done; dmesg --level=emerg,alert,crit 2>/dev/null | tail -5')[0]
    say('services: ' + ' · '.join(t.split('\n')))
    check('no service failed', not re.search(r'\bfailed\b', t), t)
    t = pc.run('ls /var/lib/hearth/crashes /var/crash /data/crashes 2>/dev/null; ls /home/%s/.local/state/hearth/crashes 2>/dev/null' % me)[0]
    say('crashes kept: ' + (t or 'none'))

    # ---- the network
    t = pc.run(as_me('nmcli --colors no -t -f STATE,CONNECTIVITY general; nmcli --colors no -t -f DEVICE,TYPE,STATE device'))
    check('NetworkManager is connected', t[1] == 0 and re.search(r'^connected', t[0], re.M), t[0])
    t = pc.run(as_me('curl -fsS -m 40 -o /dev/null -w "%{http_code} %{ssl_verify_result}" https://github.com/'), 60)
    check('a secure page is reached by name', t[0].strip().endswith('200 0'), t[0])

    # ---- sound: really playing, to the end
    make = 'import math,struct,wave;w=wave.open("/tmp/tone.wav","wb");w.setparams((2,2,48000,0,"NONE",""));w.writeframes(b"".join(struct.pack("<hh",*[int(9000*math.sin(i/17))]*2) for i in range(192000)))'
    pc.run("python3 -c '%s'; chmod 644 /tmp/tone.wav" % make)
    t = pc.run(as_me('wpctl inspect @DEFAULT_AUDIO_SINK@ | grep -E "node.(name|description)"; { timeout 20 pw-play /tmp/tone.wav; echo "ended with $?"; } & sleep 2; cat /proc/asound/card*/pcm*p/sub*/status | grep -E "state|hw_ptr"; sleep 1; cat /proc/asound/card*/pcm*p/sub*/status | grep hw_ptr; wait'), 40)[0]
    at = [int(x) for x in re.findall(r'hw_ptr *: *(\d+)', t)]
    check('sound plays on the PC\'s own sound card, to its end', 'state: RUNNING' in t and 'auto_null' not in t and len(at) > 1 and at[-1] > at[0] and 'ended with 0' in t, t)
    check('no notice\'s sound is still playing', pc.run('sleep 3; pgrep -x pw-play')[1] != 0, pc.run('ps -eo etimes,args | grep "[p]w-play"')[0])

    # ---- the apps, opened the way Mantel opens them
    for program, name, a, b in APPS:
        pc.run(as_me('setsid /usr/bin/%s >/tmp/app-%s.log 2>&1 &' % (program, name)))
        up = pc.until('pgrep -u %s -f %s' % (me, program), 15)
        time.sleep(14 if name in ('browser', 'store') else 8)
        shot('2-' + name)
        alive = pc.run('pgrep -u %s -f %s' % (me, program))[1] == 0
        check('%s opens and stays open' % name, up and alive, pc.run('tail -5 /tmp/app-%s.log' % name)[0])
        if a:
            check('and shows its page', pc.shows(a, b), pc.words[:300])
        if name == 'settings':
            check('its first page says there\'s no Bluetooth in words, and the cable that\'s in', pc.shows('None on this PC') and pc.shows('Wired'), pc.words[:500])
        pc.run('pkill -u %s -f %s' % (me, program))
        time.sleep(1.5)
    say('with the apps closed again: %d MB' % used())

    # ---- the Store has its list, from the internet
    t = pc.run('find /home/%s /data -name "catalog*.json*" -size +10k 2>/dev/null | head -5' % me)[0]
    check('the Store got its list', bool(t.strip()), t)
    t = pc.run('hearth-update status --json')
    check('the system knows its own updates\' state', t[1] == 0 and '{' in t[0], t[0])

    # ---- Steam's part (nobody signs in to Steam here), and Game Mode asked for without it: the desktop has to come back
    t = pc.run(as_me('hearth-steam check'), 40)
    check('all that Steam needs is there', t[1] == 0, t[0])
    check('the Proton that\'s built in is there', pc.run('ls -d /usr/share/hearth/proton/GE-*')[1] == 0)
    before = pc.run('stat -c %Y.%i /run/user/1000/hearth-shell-up')[0]
    pc.run(as_me('nimbus-mode steam'))
    back = pc.until('n=$(stat -c %%Y.%%i /run/user/1000/hearth-shell-up 2>/dev/null); [ -n "$n" ] && [ "$n" != "%s" ]' % before, 120)
    check('Game Mode without Steam: the desktop is back', back, pc.run('tail -8 /home/%s/.local/share/nimbus/session.log' % me)[0])
    time.sleep(12)
    shot('3-after-game-mode')

    # ---- off
    pc.run('poweroff')
    try:
        pc.p.wait(90)
        check('it turns off', True)
    except subprocess.TimeoutExpired:
        check('it turns off', False)
    say('everything together: ' + ('all right' if not fails else '%d wrong' % len(fails)))
