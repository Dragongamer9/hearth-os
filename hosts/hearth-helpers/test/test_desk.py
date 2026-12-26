"""The small programs behind Settings' pages, both ways, with stand-ins for the programs they ask."""
import json
import os
import socket
import threading
import unittest

from pair import Pair

LOG = '#!/bin/sh\nprintf "%s|" "$(basename "$0")" "$@" >> "$HOME/asked"; echo >> "$HOME/asked"\n'


class Notify(Pair):
    program = 'hearth-notify'
    F = '.config/nimbus/notify-apps.json'

    def test_all(self):
        old = json.dumps({'other': 1, 'apps': {'Zed': {'sound': True}, 'Bad': 3, 'Mail é': {'priority': 'high', 'x': 1}}})
        for f in (None, old, '{"apps": []}', '{"cut'):
            for a in (['get'], ['set', 'Zed', 'sound', 'off'], ['set', 'Mail é', 'allow', 'off'], ['set', 'New', 'priority', 'low'], ['set', 'New', 'priority', 'normal'], ['set', 'Bad', 'sound', 'on'], ['reset', 'Mail é'], ['reset', 'none']):
                if f == '{"cut':
                    self.fuzzy = ((r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'then'), (r'broken-\d{8}-\d{6}', 'broken'), (r'settings-notified/[0-9a-f]{16}', 'n'), (r'hh-[a-z0-9_]{8}', 'hh'))
                self.same(*a, files={self.F: f} if f else None)
        for a in (['set', 'Hearth Store', 'allow', 'off'], ['set', 'hearthy', 'allow', 'off'], ['set', 'Task Manager', 'allow', 'off'], ['set', 'Hearth', 'sound', 'on'], ['set', '', 'sound', 'on'], ['set', 'x' * 121, 'sound', 'on'], ['set', 'x', 'sound', 'loud'], ['set', 'x', 'y', 'on'],
                  ['set', 'a\nb', 'sound', 'on'], [], ['nope'], ['set', 'x']):
            self.same(*a)


class Services(Pair):
    program = 'hearth-services'
    ctl = LOG + '''case "$*" in
*is-enabled*) echo "$STILL";;
*"--no-pager "*.service*list-unit*|*list-unit-files*) printf 'zeta.service enabled enabled\\nalpha.service disabled enabled\\nhearth-search.service enabled enabled\\npipewire.service enabled enabled\\nx@.service disabled -\\nst.service static -\\nmas.service masked enabled\\nlin.service linked -\\n';;
*show*) printf 'Id=alpha.service\\nDescription=\\nActiveState=inactive\\nSubState=dead\\nUnitFileState=disabled\\n\\nDescription=Zeta = one\\nId=zeta.service\\nActiveState=active\\nSubState=running\\nUnitFileState=enabled-runtime\\n';;
*zeta*disable*|*disable*zeta*) echo "line one" >&2; echo "it says no" >&2; exit 1;;
esac
'''

    def test_all(self):
        t = {'systemctl': self.ctl}
        self.same('list', tools=t, check=lambda r: self.assertEqual(len(self.json(r)['services']), 6))
        for still in ('disabled', 'enabled'):
            for a in (['alpha.service', 'on'], ['alpha.service', 'off'], ['mas.service', 'on'], ['zeta.service', 'off'], ['none.service', 'on'], ['pipewire.service', 'off'], ['hearth-search.service', 'off'], ['x@.service', 'on'], ['../x.service', 'on'], ['x', 'on'], ['alpha.service', 'maybe']):
                self.same('set', *a, tools=t, env={'STILL': still})
        self.same('list')
        self.same('list', tools={'systemctl': '#!/bin/sh\necho first >&2; echo "no bus" >&2; exit 1\n'}, check=lambda r: self.assertIn('no bus', r['out']))


class Saves(Pair):
    program = 'hearth-saves'
    tool = LOG + '''case "$*" in
*broken*) echo "it broke badly" >&2; exit 1;;
*--preview*restore*|restore*--preview*) echo '{"games": {"zoo": {"files": {"/a": {"bytes": 5}}, "decision": "Processed", "change": "Same"}, "Old Game": {"files": {}}}}';;
*--preview*) echo '{"games": {"zoo": {"files": {"/a": {"bytes": 5}, "/b": {"bytes": 7}, "/c": {}}, "decision": "Processed", "change": "New"}, "Abc é": {}}}';;
*) echo '{"overall": {"processedGames": 2, "processedBytes": 12}}';;
esac
'''

    def test_all(self):
        t = {'ludusavi': self.tool}
        there = {'Saved Games/Backups/x': ''}
        old = lambda home: os.utime(home + '/Saved Games/Backups', (1_700_000_000, 1_700_000_000))
        self.same('status', tools=t, files=there, setup=old, check=lambda r: self.assertEqual([g['name'] for g in self.json(r)['games']], ['Abc é', 'zoo', 'Old Game']))
        for a in (['status'], ['backup'], ['backup', 'zoo', 'Abc é'], ['restore'], ['restore', 'zoo'], ['backup', 'broken'], ['nope'], []):
            self.same(*a)
            self.same(*a, tools=t)
            self.same(*a, tools=t, files=there, setup=old)


class Printq(Pair):
    program = 'hearth-printq'
    tools = {'lpstat': LOG + '''case "$*" in
-p) printf 'printer Office is idle.  enabled since today\\n\\tReady to print\\nprinter Lab now printing Lab-12.  enabled\\nprinter Old disabled since x -\\n\\treason unknown\\nprinter Odd is odd\\n';;
"-W completed -o") for i in $(seq 1 20); do echo "Office-$i  tester  $i  Mon 01"; done;;
"-W not-completed -o") printf 'Lab-12  tester  2048  Tue 02 Dec\\nOffice-A-7   someone 10\\nnot a job line\\nOffice-8 x y\\n';;
*-l*) printf 'Lab-12  tester 2048 Tue\\n\\tStatus: fine\\nOffice-A-7 someone 10\\n\\tAlerts: job-hold-until-specified\\nOffice-8 x y\\n\\tis Held now\\n';;
esac
''', 'lpq': "#!/bin/sh\nprintf 'Rank Owner Job File(s) Total Size\\nactive tester 12 My file.pdf 2048 bytes\\n1st someone 7 b 10 bytes\\n'\n", 'lp': LOG, 'cancel': LOG + 'case "$1" in Bad*) echo "cancel: no such job" >&2; exit 1;; Quiet*) exit 1;; esac\n',
             'scanimage': LOG + '''case "$1" in -L) printf "device \\`airscan:e0:Brother MFC' is a eSCL Brother MFC ip=1.2.3.4\\ndevice \\`v4l:/dev/video0' is Noname cam\\ndevice \\`bad;x' is a x\\n";; -d) case "$2" in ok*) echo png > "$7";; *) echo one >&2; echo "scanimage: busy" >&2; exit 1;; esac;; esac\n'''}

    def test_all(self):
        self.same('jobs', tools=self.tools, env={'USER': 'tester'}, check=lambda r: self.assertEqual([j['state'] for j in self.json(r)['jobs']], ['printing', 'held', 'held']))
        self.same('jobs', tools={'lpstat': self.tools['lpstat']}, env={'LOGNAME': 'someone'})
        for a in (['cancel-all'], ['cancel', 'Lab-12'], ['hold', 'Lab-12'], ['resume', 'Office-A-7'], ['cancel', 'Bad-1'], ['cancel', 'Quiet-1'], ['cancel', '-u'], ['hold', 'x;y-1'], ['cancel'], ['scanners'], ['scan-test', 'ok:1'], ['scan-test', 'airscan:e0:B'], ['scan-test', 'a;b'], ['nope']):
            self.same(*a, tools=self.tools, env={'USER': 'tester'})
        for a in (['jobs'], ['cancel', 'a-1'], ['scanners']):
            self.same(*a)


class Menu(Pair):
    program = 'hearth-menu'
    D = '.local/share/applications/'
    files = {'sys/applications/app.desktop': '# top\n[Desktop Entry]\nName=App\nName[de]=Äpp\nComment[fr]=x\nExec=app %f\nCategories=Qt;Game;Extra;\nNoDisplay=true\n\n[Desktop Action a]\nName=Other\nExec=o\n',
             'sys/applications/latin.desktop': b'[Desktop Entry]\nName=Caf\xe9\nExec=c\nType=Application',
             'sys/applications/hid.desktop': '[Desktop Entry]\nName=H\nExec=h\nHidden=true\n', 'sys/applications/link.desktop': '[Desktop Entry]\nType=Link\nName=L\nURL=x\n',
             D + 'mine.desktop': '[Desktop Entry]\nName=Mine\nExec=m\n', D + 'ed.desktop': '[Desktop Entry]\nName=Ed\nExec=e\nX-Hearth-Edited=true\n', D + 'hearth-menu-my-app.desktop': '[Desktop Entry]\nName=My App\nExec=e\nX-Hearth-Edited=true\n'}
    env = {'XDG_DATA_DIRS': '~/sys'}

    def test_all(self):
        self.same('list', files=self.files, env=self.env, check=lambda r: self.assertEqual(len(self.json(r)['apps']), 5))
        for i in ('app', 'latin', 'mine', 'ed', 'none', 'hid', '../x'):
            for ch in ('{}', '{"name": "Neu é"}', '{"name": ""}', '{"comment": null, "icon": " i "}', '{"exec": "a\\nb"}', '{"category": "Office"}', '{"category": ""}', '{"category": "No"}', '{"terminal": 1, "hidden": false}', '{"hidden": true}', '{"what": 1}', '[]', '{bad', '{"name": 5}'):
                self.same('save', i + '.desktop', files=self.files, env=dict(self.env, HEARTH_INPUT=ch))
            self.same('reset', i + '.desktop', files=self.files, env=self.env)
        for ch in ('{"name": "My App", "exec": "x --y"}', '{"name": "!!", "exec": "x", "category": "Game", "terminal": true}', '{"name": "x"}', '{}'):
            self.same('new', files=self.files, env=self.env, stdin=ch)
        self.same('nope')


class Phone(Pair):
    program = 'hearth-phone'
    tool = LOG + 'case "$1" in --is-enabled) echo noise; echo \'{"enabled": true}\';; --turn-off) echo "one" >&2; echo "it stays on" >&2; exit 1;; esac\n'

    def serve(self, home, answers):
        s = socket.socket(socket.AF_UNIX)
        s.bind(home + '/c.sock')
        s.listen(5)
        s.settimeout(20)

        def go():
            while True:
                try:
                    c, _ = s.accept()
                except OSError:
                    return
                try:
                    q = c.makefile().readline()
                    with open(home + '/asked', 'a') as f:
                        f.write(q)
                    c.sendall(b'{"event": "news"}\nnot json\n' + answers + b'\n' if answers else b'')
                    c.close()
                except OSError:
                    pass
        threading.Thread(target=go, daemon=True).start()

    def test_all(self):
        env = {'HEARTH_CONNECT_SOCKET': '~/c.sock', 'HEARTH_CONNECT_BIN': '~/bin/hearth-connect'}
        t = {'hearth-connect': self.tool}
        phones = [json.dumps({'ok': True, 'data': {'devices': d, 'x': 1.0}}).encode() for d in (
            [], [{'id': 'a', 'name': 'Pixel é', 'paired': True, 'reachable': False}], [{'id': 'a', 'name': 'A', 'paired': True}, {'id': 'b', 'name': 'B', 'paired': True, 'reachable': True, 'battery': {'charge': 81, 'charging': False}}, {'id': 'c', 'name': 'C'}],
            [{'id': 'b', 'name': 'B', 'paired': True, 'reachable': True, 'battery': {'charge': -1}}])]
        for a in (['state'], ['tile'], ['call', 'ring'], ['on'], ['off'], ['nope']):
            self.same(*a, env=env)
            self.same(*a, env=env, tools=t)
            for ans in phones + [b'{"ok": true}', b'{"ok": true, "data": [1, 2]}', b'{"ok": false, "error": "no phone"}', b'{"ok": false}', b'']:
                self.same(*a, env=env, tools=t, setup=lambda h, ans=ans: self.serve(h, ans))
        self.same('call', 'send', env=dict(env, HEARTH_INPUT='{"b": 1, "a": "é"}'), tools=t, setup=lambda h: self.serve(h, b'{"ok": true, "data": {"sent": 1}}'), check=lambda r: self.assertIn('"b": 1', r['files']['asked'][2]))


if __name__ == '__main__':
    unittest.main()
