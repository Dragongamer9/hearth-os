#!/usr/bin/env python3
"""(only on hearth/stick-try) The first start, its page filled in, the desktop: again and again, and what was going on when it didn't come.
   first_page_again.py DISK VARS CARD TIMES"""
import os, random, shutil, string, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, say
DISK, VARS, CARD, TIMES = sys.argv[1:5]
lost, took = 0, []
for n in range(int(TIMES)):
    shutil.copyfile(DISK, 'one.img'); shutil.copyfile(VARS, 'one.vars')
    pw = ''.join(random.choice(string.ascii_lowercase) for _ in range(12))
    pc = Pc('one', ['-global', 'ICH9-LPC.disable_s3=0', '-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=one.vars'], ['one.img'], memory=6144, plain=CARD == 'std')
    try:
        if not pc.listen() or not pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 120):
            say('LOST %d: no first page' % n); lost += 1; continue
        time.sleep(4)
        pc.type('Chris Test'); pc.key('ret', 'ret'); pc.type(pw); pc.key('ret'); pc.type(pw); pc.key('ret')
        t = time.time()
        if pc.until('[ -e /run/user/1000/hearth-shell-up ]', 75):
            took.append(round(time.time() - t))
        else:
            lost += 1
            pc.picture('hearth-scratch-lost-%s-%d' % (CARD, n))
            say('LOST %d: WORDS %s' % (n, pc.words[:900]))
            for c in ('cat /run/log/login.log | tail -15', 'tail -40 /run/log/greeter.log', 'cat /etc/passwd | tail -2; ls -la /home /run/user/*; loginctl list-sessions', 'ps -eo pid,ppid,user,etimes,stat,args | grep -v "\\[" | cut -c1-130 | tail -45', 'dmesg | tail -12', 'tail -25 /home/chris/.local/share/nimbus/session.log; tail -15 /home/chris/.local/share/nimbus/firebox.log; tail -30 /run/user/1000/nimbus-shell.log', 'tail -20 /home/chris/.local/state/hearth/log/dbus.log; cat /proc/loadavg'):
                say('LOST %d: %s:: %s' % (n, c[:40], pc.run(c)[0][-2600:].replace('\n', ' | ')))
    finally:
        pc.p.kill(); pc.p.wait()
say('FIRST-PAGE %s: %d of %s lost; seconds until the desktop: %s' % (CARD, lost, TIMES, sorted(took)))
sys.exit(1 if lost else 0)
