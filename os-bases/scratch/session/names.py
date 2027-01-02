#!/usr/bin/env python3
"""Our commands' new names (../names.list, parts.d/99-names.sh) in a virtual PC started from its drive: each new name runs the right program, the old
ones still run, Tab offers only the new ones, and the log calls our programs by them, asked by either name.   names.py DISK FIRMWARE_SETTINGS"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS = sys.argv[1:3]
OLD = re.compile(r'(?<![\w/.-])(?:hearth|nimbus)(?:-[\w-]+|fetch)?(?![\w/.-])')
pc = Pc('names', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK], memory=6144, plain=True)


def done():
    if pc.p.poll() is None:
        pc.p.kill()
        pc.p.wait()
    print('the new names: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def put(path, text):
    """A file inside, a piece at a time (the line to it takes short ones)."""
    import base64
    b = base64.b64encode(text.encode()).decode()
    pc.run('rm -f %s.b' % path)
    for i in range(0, len(b), 700):
        pc.run("printf %%s '%s' >> %s.b" % (b[i:i + 700], path))
    return pc.run('base64 -d %s.b > %s && sha256sum < %s' % (path, path, path))[0]


if not check('it starts from its drive', pc.listen()) or not check('the first page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 150)):
    done()
names = [l.split() for l in pc.run('cat /usr/share/brackhorn/names')[0].split('\n') if len(l.split()) == 3]
check('the list of names is there', len(names) > 60, len(names))
say('%d names: %d links, %d that run under their old name, %d the desktop has' % tuple([len(names)] + [sum(n[2] == k for n in names) for k in ('link', 'run', 'theirs')]))

# ---- every one of them leads to its program, and every old one is still there
put('/tmp/lead.sh', r'''while read -r old new how; do
  [ -x "/bin/$old" ] || [ -L "/bin/$old" ] || echo "WRONG: $old is gone"
  # (an extra of the Store's: its command leads nowhere until somebody gets it, by either name)
  if [ ! -e "/bin/$old" ] && [ "$how" = link ] && [ "$(readlink "/bin/$new")" = "$old" ]; then echo "later $new"; continue; fi
  case $how in
    link) [ "$(readlink -f "/bin/$new")" = "$(readlink -f "/bin/$old")" ] && [ "$(command -v "$new")" != "" ] || echo "WRONG: $new isn't $old" ;;
    run) [ -x "/bin/$new" ] && [ "$(tail -1 "/bin/$new")" = "exec /bin/$old \"\$@\"" ] || echo "WRONG: $new doesn't start $old" ;;
    theirs) n=brackhorn-${old#*-}; [ "$(readlink -f "/bin/$n")" = "/usr/lib/brackhorn/$n" ] || echo "WRONG: $n isn't the desktop's" ;;
  esac
done < /usr/share/brackhorn/names
for f in /bin/hearth-* /bin/nimbus-* /bin/hearthfetch /bin/nimbus; do grep -q "^${f##*/} " /usr/share/brackhorn/names || echo "WRONG: ${f##*/} has no new name"; done
echo looked''')
t = pc.run('bash /tmp/lead.sh', 120)[0]
later = set(re.findall(r'^later (\S+)', t, re.M))
check('each leads to the right program, and the old ones are all there', t.split('\n')[-1:] == ['looked'] and 'WRONG' not in t, t[:900])

# ---- and runs it: those that act by the name they're called by, and some of the others
def same(new, old, args='', has=''):
    a, b = pc.run('%s %s' % (new, args), 40), pc.run('%s %s' % (old, args), 40)
    check('%s is %s' % (new, old), a[1] == b[1] and a[1] not in (124, 126, 127) and a[0].split('\n')[0] == b[0].split('\n')[0] and has in a[0], '%s / %s' % (a, b))


same('brackhorn-sys', 'hearth-sys', 'timedatectl show -p Timezone', 'Timezone=')
same('brackhorn-ctl', 'hearth-ctl', 'systemctl is-active login', 'active')
same('brackhorn-find', 'hearth-find')
same('brackhorn-handy', 'hearth-handy', 'lsusb')
same('brackhorn-log', 'hearth-log', 'show start -n 1', 'start')
same('brackhorn-update', 'hearth-update', 'status --json', '{')
same('brackhorn-time', 'hearth-time', '--version')
same('brackhorn-calendar', 'hearth-calendar', '--version')
same('brackhorn-write', 'hearth-write', '--version')
same('brackhorn-fetch', 'hearthfetch', '--version')
t = pc.run('hearth-log what')[0]
check('how to use one is told by its new name', 'usage: brackhorn-log ' in t, t)
# What they tell about themselves: our name, and their own new one.
for c in ('brackhorn-time --help', 'brackhorn-time --version', 'brackhorn-office --help', 'brackhorn-office --version', 'brackhorn-fetch --help', 'brackhorn-fetch --version', 'brackhorn-text --help', 'brackhorn-player --help',
          'brackhorn-photos --help', 'brackhorn-documents --help', 'brackhorn-tools --version', 'brackhorn-settings-app --help', 'brackhorn-settings-app --version', 'brackhorn-store-app --help', 'brackhorn-files-app --help', 'brackhorn-file-chooser --help',
          'brackhorn-task-manager --help', 'brackhorn-notes-app --help', 'brackhorn-send-to-tv --help', 'brackhorn-link', 'brackhorn-win'):
    t = pc.run(c, 30)[0]
    check('%s says what it is' % c, c.split()[0] in t and not re.search(r'\bHearth\b|(?<![\w/.-])hearth-(?!workspace)[a-z-]+(?![\w./-])', t), t[:400])
t = pc.run('brackhorn-fetch --no-logo --color never', 30)[0]
check("the PC's summary has a row Brackhorn with its version", re.search(r'^Brackhorn +\d', t, re.M) and 'Hearth' not in t, t)
t = pc.run('brackhorn-fetch --color never', 30)[0].split('\n')
check('and the horns beside it', len(t) > 12 and t[1].startswith(' ##') and t[1][:30].rstrip().endswith('##'), t[:6])
# What went wrong is told by the name people know.
for c, name in (('hearth-part install x', 'brackhorn-part: '), ('brackhorn-office --no-such-thing', 'brackhorn-office: '), ('brackhorn-text --no-such-thing', 'brackhorn-text: ')):
    t = pc.run(c, 30)[0]
    check('%s: what went wrong' % c, t.startswith(name) or '\n' + name in t, t[:300])
# The calendar is the clock's program, which looks at what it was called: its window is the calendar's.
pc.run('cat > /tmp/window.sh <<"E"\nexport XDG_RUNTIME_DIR=$(ls -d /run/user/*/ | head -1); export WAYLAND_DISPLAY=$(ls $XDG_RUNTIME_DIR | grep -x "wayland-[0-9]*" | head -1) HOME=/tmp/window GDK_BACKEND=wayland\nmkdir -p $HOME; exec timeout 60 brackhorn-calendar\nE')
who = pc.run('stat -c %U $(ls -d /run/user/*/ | head -1)')[0].strip()
pc.run('(su -s /bin/sh -c "sh /tmp/window.sh" %s > /tmp/window.log 2>&1 &) ' % who)
there = pc.until("ps -eo args= | grep -qE '^/bin/hearth-calendar'", 20)
check('the calendar runs as the calendar', there, pc.run("tail -5 /tmp/window.log; ps -eo args= | grep -i calendar | head")[0])
pc.run("pkill -f '^/bin/hearth-calendar'")

# ---- Tab, in a shell as Terminal has it
put('/tmp/tab.py', r'''import os, pty, re, select, sys, time
def shell():
    pid, fd = pty.fork()
    if pid == 0:
        os.environ.update(TERM='dumb', HOME='/tmp/tab-home', COLUMNS='200')
        os.makedirs('/tmp/tab-home', exist_ok=True); os.chdir('/tmp/tab-home')
        os.execv('/bin/bash', ['bash', '--rcfile', '/etc/bash.bashrc', '-i'])
    return fd
def heard(fd, t=1.5):
    o = b''
    while select.select([fd], [], [], t)[0]:
        try: o += os.read(fd, 65536)
        except OSError: break
    return o.decode(errors='replace')
fd = shell(); heard(fd, 3)
os.write(fd, b'bind "set page-completions off"; bind "set completion-query-items 0"; bind "set enable-bracketed-paste off"; PS1="@ "\n'); heard(fd)
for keys in sys.argv[1:]:
    os.write(fd, keys.encode().decode('unicode_escape').encode())
    print('== %r' % keys); print(re.sub(r'\x1b\[[0-9;?]*[A-Za-z]', '', heard(fd)).replace('\r', '\n').replace('\x07', ''))
    os.write(fd, b'\x03'); heard(fd, 0.4)
''')


def tab(keys):
    return pc.run("python3 /tmp/tab.py '%s'" % keys, 60)[0].split('==', 1)[-1].split('\n', 1)[-1]


t = tab(r'brackhorn-\t\t')
offered = set(re.findall(r'\bbrackhorn-[\w-]+', t))
want = {n[1] for n in names if n[2] != 'theirs'} - later | {'brackhorn-settings', 'brackhorn-files', 'brackhorn-terminal'}
check('Tab offers every new name', want <= offered, sorted(want - offered)[:20])
for keys in (r'brackhorn-\t\t', r'h\t\t', r'hear\t\t', r'n\t\t', r'nimb\t\t', r'\t\t', r'true; hea\t\t'):
    t = tab(keys)
    left = [x for x in OLD.findall(t.split('\n', 1)[-1] if '\n' in t else '')]
    check('Tab after %s shows no old name' % keys, not left, (left[:8], t[:300]))
check('Tab still offers the rest', 'head' in tab(r'hea\t\t'))
t = tab(r'hearth-dri\t')
check('Tab after an old name puts the new one there', 'brackhorn-drives' in t, t)
t = tab(r'nimbus-ses\t')
check("nimbus-session's is its own, not hearth-session's", 'brackhorn-desktop-session' in t, t)
pc.run(r"mkdir -p /tmp/tab-home/bin; printf '#!/bin/sh\n' > /tmp/tab-home/bin/hearth-from-the-store; chmod +x /tmp/tab-home/bin/hearth-from-the-store")
t = tab(r'PATH=$PATH:/tmp/tab-home/bin\nhearth-from\t')
check('one without a new name is offered as it is', 'hearth-from-the-store' in t, t)
t = tab(r'/bin/hearth-dri\t')
check('a whole path is left as it is', '/bin/hearth-drives' in t, t)
t = tab(r'hearth-log show start -n 1\n')
check('an old name runs when typed', 'a new start' in t or '| start' in t, t)

# ---- the log
pc.run('timedatectl set-timezone America/Denver; sleep 2')
t = pc.run('hearth-log show -n 3000')[0]
check('new lines say brackhorn-…', re.search(r'\| brackhorn-sys\[\d+\S* \| .*time zone', t), t[-400:])
base = '/data/system/log/hearth'
pc.run(r"printf '2026-12-29 17:40:03.123 -0600 | 12.345 | ERROR | hearth-sys[9] | said before the new name | wrong |\n' > %s/00000-001.log" % base)
by = [pc.run('%s-log show %s-sys -n 5000' % (a, b))[0] for a in ('hearth', 'brackhorn') for b in ('hearth', 'brackhorn')]
check('either name finds them, the old lines too', len(set(by)) == 1 and 'said before the new name' in by[0] and 'time zone' in by[0], [len(x) for x in by])
check('an old line is shown with the new name', '| brackhorn-sys[9] |' in by[0] and 'hearth-sys[' not in by[0], by[0][:200])
t = pc.run('journalctl -o cat --no-pager -t hearth-sys; echo; journalctl -o json --no-pager -t brackhorn-sys | tail -1')[0]
check('journalctl does as well', 'said before the new name' in t and '"SYSLOG_IDENTIFIER":"brackhorn-sys"' in t.replace(' ', ''), t[-300:])

# ---- what's read of the system itself
t = pc.run('. /etc/os-release; echo "$PRETTY_NAME"; cat /proc/sys/kernel/hostname; cat /etc/hosts')[0]
check("the system's name and this PC's are Brackhorn", t.startswith('Brackhorn\nbrackhorn\n') and 'hearth' not in t.lower(), t)
done()
