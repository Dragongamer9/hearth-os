#!/usr/bin/env python3
"""Installs Hearth from its USB stick in a virtual PC the way a person does (tests.d/72-install-screens.sh): the stick starts, the
installer is on the screen, everything is filled in on its keyboard, and the PC starts from its own drive to the sign-in.

  drive_install.py STICK DRIVE FIRMWARE_SETTINGS"""
import os
import random
import re
import string
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

STICK, DRIVE, VARS = sys.argv[1:4]
PASSWORD = ''.join(random.choice(string.ascii_lowercase) for _ in range(9)) + str(random.randint(10, 99))
FIRMWARE = ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS]
GL = os.path.exists('/dev/dri/renderD128')


def finish(pc):
    if pc.p.poll() is None:
        for f in ('/run/log/login.log', '/run/log/greeter.log', '/run/log/installer.log'):
            print('\n===== ' + f + '\n' + pc.run('tail -n 60 ' + f)[0][-6000:], flush=True)
        print(pc.run('ps -eo user,pid,args | grep -v "\\[" | cut -c1-140; ls -la /run/hearth /run/user/*')[0][-6000:], flush=True)
        pc.p.kill()
    print('drive_install: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
    sys.exit(1 if fails else 0)


def must(pc, what, good, more=''):
    if not check(what, good, more):
        pc.picture('hearth-scratch-install-stuck')
        finish(pc)


# ---------------------------------------------------------------- the stick (a card that can't draw in 3D: the harder one)
pc = Pc('stick', FIRMWARE, [STICK, DRIVE], gl=False, memory=4096)
if not check('the stick starts', pc.listen()):
    print(open('console-stick.log', errors='replace').read()[-6000:])
    finish(pc)
early = pc.run('[ -e /run/hearth/started-ok ] && ! pgrep -f hearth-install-app')
check('it isn\'t called a good start before the installer is there', early[1] != 0)
must(pc, 'the installer is on the screen', pc.until('grep -q installer /run/hearth/started-ok', 120), pc.run('tail -20 /run/log/login.log')[0])
time.sleep(3)
check('it has something on it', pc.picture('hearth-scratch-install-1-welcome') > 8)
who = pc.run('ps -eo user=,args= | grep -E "hearth-install-app|labwc" | grep -v grep')[0]
check('the installer is root\'s and the window manager isn\'t', re.search(r'^root .*hearth-install-app', who, re.M) and re.search(r'^greeter .*labwc', who, re.M) and not re.search(r'^root +(/\S*/)?labwc', who, re.M), who)
check('nobody is asked to sign in', pc.run('pgrep -x quickshell')[1] != 0)

pc.key('up', 'up', wait=0.6)            # from the end: Turn off, Let's go
pc.key('ret')
time.sleep(4)
pc.picture('hearth-scratch-install-2-internet')
pc.key('down', wait=0.6)
pc.key('ret')                           # Skip
time.sleep(6)
pc.picture('hearth-scratch-install-3-drive')
pc.key('ret')                           # Use the whole drive (the only one: the stick isn't offered)
time.sleep(2)
pc.key('down', wait=0.6)
pc.key('ret')                           # Erase this drive
time.sleep(1.5)
pc.picture('hearth-scratch-install-4-erase')
pc.key('ret')                           # Yes, erase this drive
time.sleep(2)
pc.key('ret', wait=0.6)                 # into Your name
pc.type('Sam Smith')
for _ in range(2):                      # Password, Password again: each field has its Keyboard button after it
    pc.key(*['tab'] * (6 if _ == 0 else 2), wait=0.4)
    pc.key('ret', wait=0.6)
    pc.type(PASSWORD)
time.sleep(1)
pc.picture('hearth-scratch-install-5-you')
pc.key('tab', 'tab', 'tab', 'tab', 'tab', wait=0.4)     # its Keyboard, No password, Ask, Back, Next
pc.key('ret')
time.sleep(4)
pc.picture('hearth-scratch-install-6-time')
pc.key('up', wait=0.6)                  # the last one: Next
pc.key('ret')
time.sleep(2)
pc.picture('hearth-scratch-install-7-review')
check('nothing was written to the drive so far', subprocess.run(['cmp', '-n', '67108864', DRIVE, '/dev/zero']).returncode == 0)
pc.key('down', wait=0.6)
pc.key('ret')                           # Install Hearth OS
must(pc, 'the install starts', pc.until('pgrep -x hearth-install', 20, 0.3))
time.sleep(12)
pc.picture('hearth-scratch-install-8-installing')
must(pc, 'the install ends', pc.until('! pgrep -x hearth-install', 1200, 5))
time.sleep(3)
pc.picture('hearth-scratch-install-9-done')
pc.key('down', wait=0.6)
pc.key('ret')                           # Turn off
try:
    pc.p.wait(90)
except subprocess.TimeoutExpired:
    must(pc, 'Turn off on the last page turns the PC off', False)

# ---------------------------------------------------------------- its own drive, without the stick
table = subprocess.run(['sfdisk', '-d', DRIVE], capture_output=True, text=True).stdout
esp = re.search(r'start= *(\d+).*C12A7328', table, re.I)
if not check('the drive has Hearth\'s partitions', esp and 'HEARTH-DATA' in table, table):
    finish(pc)
at = '%s@@%d' % (DRIVE, int(esp[1]) * 512)
subprocess.run(['mcopy', '-n', '-i', at, '::/hearth/a/cmdline', 'installed-cmdline'], check=True)
line = open('installed-cmdline').read().strip('\0\n ')
check('its start line doesn\'t ask for the installer or a test\'s shell', 'hearth.installer' not in line and 'hearth.test' not in line, line)
open('installed-cmdline', 'w').write(line + ' console=ttyS0 hearth.test.shell=ttyS1\n')
subprocess.run(['mcopy', '-o', '-i', at, 'installed-cmdline', '::/hearth/a/cmdline'], check=True)

pc = Pc('installed', FIRMWARE, [DRIVE], gl=GL, memory=6144)
if not check('the PC starts from its own drive', pc.listen()):
    print(open('console-installed.log', errors='replace').read()[-6000:])
    finish(pc)
must(pc, 'to the sign-in', pc.until('grep -q "login screen" /run/hearth/started-ok && ls /run/user/*/hearth-greeter-ready', 150), pc.run('tail -20 /run/log/login.log')[0])
time.sleep(4)
check('which has something on it', pc.picture('hearth-scratch-installed-sign-in') > 8)
check('the person is there, with a hashed password', pc.run('grep "^sam:x:1000:" /etc/passwd && grep "^sam:.6." /etc/shadow')[1] == 0)
check('their password is nowhere in what was written about it', pc.run('grep -rl %s /etc /run/log /var/log /run/hearth 2>/dev/null' % PASSWORD)[0] == '')
pc.type('notright')
pc.key('ret')
time.sleep(7)
signed_in = 'loginctl list-sessions --no-legend | awk \'$3=="sam"\' | grep -q .'
check('a wrong password doesn\'t sign in', pc.run(signed_in)[1] != 0)
pc.type(PASSWORD)
pc.key('ret')
check('the one typed in the installer does', pc.until(signed_in, 30))
if GL:
    if check('and the desktop is up', pc.until('[ -e /run/user/1000/hearth-shell-up ]', 150)):
        time.sleep(12)
        pc.picture('hearth-scratch-installed-desktop')
else:
    say('no render node here: the desktop itself wasn\'t tried on the installed PC')
finish(pc)
