#!/usr/bin/env python3
"""Windows programs in a virtual PC started from its drive (tests.d/37-windows-programs.sh): what a person does with them is windows_inside.py, run there
as that person.   windows_programs.py DISK FIRMWARE_SETTINGS SECOND_DISK"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pc import Pc, check, fails, say  # noqa: E402

DISK, VARS, TWO = sys.argv[1:4]
pc = Pc('windows', ['-drive', 'if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd', '-drive', 'if=pflash,format=raw,file=' + VARS], [DISK, TWO], memory=6144, plain=True)
if check('it starts from its drive', pc.listen()) and check('the first page is on the screen', pc.until('[ -e /run/hearth/started-ok ] && ls /run/user/*/hearth-greeter-ready', 150)):
    # (the system puts the second drive in by itself, as it does a person's)
    check('the second drive is there', pc.until('ls /run/media/*/*/inside.py', 60), pc.run('mount | grep vdb; ls -l /run/media /run/media/*')[0])
    at = os.path.dirname(pc.run('ls /run/media/*/*/inside.py')[0].split('\n')[0]) or '/nowhere'
    say(at, '·', pc.run('mkdir -p /home/hearth && chown hearth: /home/hearth; id hearth; command -v hearth-winapps')[0])
    said, code = pc.run("timeout -k 3 280 su -s /bin/sh -c 'HOME=/home/hearth USER=hearth PATH=/usr/bin:/bin python3 \"%s/inside.py\"' hearth" % at, 300)
    for line in said.split('\n'):
        say('  ' + line[:700])
    check('a person used both', code == 0 and 'ALL RIGHT' in said, 'ended with %s' % code)
    check('the PC goes on as before', pc.run('[ -e /run/hearth/started-ok ] && echo fine')[0] == 'fine')
if pc.p.poll() is None:
    pc.p.kill()
    pc.p.wait()
print('Windows programs: %s' % ('everything worked' if not fails else '%d wrong: %s' % (len(fails), '; '.join(fails))))
sys.exit(1 if fails else 0)
