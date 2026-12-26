"""hearth-home-server, both ways. Everything it would run is a stand-in that writes down what it was asked, word for word
and in order, so nothing real is ever started, stopped or changed; the two lists have to be the same. (Commands that only
look, like findmnt or systemctl show, answer but aren't written down: how often each looks may differ.)"""
import json
import os
import re
import unittest

from pair import CRASH_BIN, ROOT, Pair

REAL = os.path.join(ROOT, 'os', 'system_files', 'usr', 'libexec', 'nimbus', 'hearth-home-server-helper')
SET = '.config/nimbus/home-server.json'
STATE = '.local/state/nimbus/'
LOG = ('#!/usr/bin/python3\nimport json, os, sys\n'
       'def note(*a):\n    with open(os.path.join(os.environ["HOME"], "asked"), "a") as f:\n        f.write(json.dumps(a) + "\\n")\n'
       'a = sys.argv[1:]\n')
# The root helper: its real rules when they're looked up, a stand-in when it's run.
HELPER = ('#!/usr/bin/python3\nREAL = %r\nif __name__ != "__main__":\n    __file__ = REAL\n    exec(compile(open(REAL).read(), REAL, "exec"), globals())\n'
          'else:\n' % REAL + ''.join('    ' + l + '\n' for l in LOG.splitlines()[1:]) + '''
    said = "" if sys.stdin.isatty() else sys.stdin.read()
    note("root", a, said)
    mode = os.environ.get("ROOT_SAYS", "")
    if mode == "refused":
        sys.exit(126)
    if mode == "no":
        print(json.dumps({"ok": False, "error": "The drive isn't there \\u2713"})); sys.exit(1)
    if mode == "noise":
        print("something else"); sys.exit(0)
    extra = {"receive-add": {"user": "ally-3f9a", "code": "made-up-code"}, "person-folder": {"folder": os.path.join(os.environ["HOME"], "People/sam"), "quota": "none", "note": "n"},
             "wol": {"note": "on"}, "app-log": {"lines": ["one"]},
             "drives": {"drives": [{"model": "Big", "sizeText": "4 TB", "system": False, "mounts": ["/mnt/gone", "[SWAP]"], "total": 10, "used": 3}, {"system": True, "mounts": ["/"]}]}}
    print("a line before it"); print(json.dumps(dict({"ok": True, "did": a[:1]}, **extra.get(a[0], {}))))
''')
TOOLS = {
    'pkexec': LOG + 'note("pkexec", [os.path.basename(a[0])] + a[1:])\nos.execv(a[0], a)\n',
    'systemctl': LOG + '''
w = [x for x in a if not x.startswith("-")]
if w[0] == "is-active":
    sys.exit(0 if w[1] in os.environ.get("RUNNING", "").split() else 3)
if w[0] == "show" and "Id" in a:
    print("loaded\\nsunshine.service"); sys.exit(0)
if w[0] == "show":
    print("LoadState=loaded\\n" + os.environ.get("SHOWS", "ActiveState=inactive").replace(",", "\\n")); sys.exit(0)
if w[0] == "list-units":
    print(os.environ.get("UNITS", "")); sys.exit(0)
note("systemctl", a)
''',
    'findmnt': '#!/bin/sh\ncase "$*" in *-J*) printf \'{"filesystems":[{"target":"/","fstype":"%s","source":"/dev/nvme0n1p3[/root]"}]}\' "${FSTYPE:-ext4}";; *) echo "/dev/nvme0n1p3[/root]";; esac\n',
    'lsblk': '#!/bin/sh\necho \'{"blockdevices":[{"name":"nvme0n1p3","type":"part","children":[{"name":"nvme0n1","type":"disk"}]}]}\'\n',
    'journalctl': '#!/bin/sh\n[ -n "$JOURNAL" ] && printf "$JOURNAL"\nexit ${JOURNAL_EXIT:-0}\n',
    'podman': LOG + 'note("podman", a)\n', 'docker': LOG + 'note("docker", a)\n', 'nft': LOG + 'note("nft", a)\n', 'smbpasswd': LOG + 'note("smbpasswd", a)\n',
}
TS = {'BackendState': 'Running', 'CurrentTailnet': {'Name': 'home'}, 'User': {'7': {'LoginName': 'sam@example.com'}},
      'Self': {'UserID': 7, 'HostName': 'chris-pc', 'DNSName': 'chris-pc.tail1.ts.net.', 'TailscaleIPs': ['100.64.0.1', 'fd7a:115c:a1e0::1']},
      'Peer': {'b': {'HostName': 'Zed', 'DNSName': 'zed.tail1.ts.net.', 'OS': 'linux', 'UserID': 7, 'TailscaleIPs': ['100.64.0.3'], 'Online': True, 'LastSeen': '2026-12-01T00:00:00Z'},
               'a': {'HostName': 'phone', 'DNSName': 'phone.tail1.ts.net.', 'OS': 'iOS', 'UserID': 7, 'TailscaleIPs': ['100.64.0.2'], 'Online': False},
               'c': {'HostName': 'ally', 'DNSName': 'ally.tail1.ts.net.', 'OS': 'linux', 'UserID': 7, 'TailscaleIPs': ['100.64.0.4'], 'Online': True}}}
LINK = {'running': True, 'host': 'chris-pc.hearth', 'address': '10.77.0.1',
        'peers': [{'name': 'Ally', 'host': 'ally.hearth', 'address': '10.77.0.2', 'connected': True, 'relay': False}]}
NET = dict(TOOLS, **{
    'tailscale': LOG + 'if a[0] == "status":\n    print(json.dumps(%r))\nelif a[0] == "ping":\n    print("pong from x via " + ("DERP(nyc)" if a[-1].endswith(".3") else "192.168.1.4:41641") + " in 12.5ms")\nelse:\n'
                       '    note("tailscale", a)\n    sys.exit(int(os.environ.get("TS_EXIT", "0")))\n' % (TS,),
    'hearth-link': LOG + 'print(json.dumps(%r))\n' % (LINK,)})
A, B = 'aaaaaaaaaaa1', 'bbbbbbbbbbb2'
J = 'ccccccccccc3'


def settings(**kw):
    d = {'zebra': 1, 'shares': [{'id': A, 'name': 'Games', 'path': '~/Games', 'on': True, 'write': True, 'reach': 'home', 'recycle': True, 'snapshots': False, 'users': ['sam'], 'people': {'mia': 'read'}},
                                {'id': B, 'name': 'Ünused', 'path': '~/gone', 'on': False}],
         'people': [{'name': 'mia', 'pwSet': 5, 'folder': '', 'quotaGb': 0}, {'name': 'leo', 'pwSet': 5, 'folder': '~/People/leo', 'quotaGb': 20}],
         'backups': [{'id': J, 'name': 'Nightly', 'shares': [A, B, 'x'], 'target': {'kind': 'drive', 'path': '/mnt/b'}, 'every': 'daily', 'at': '03:00', 'day': 6, 'keep': {'daily': 7}, 'on': True}],
         'receive': {'on': True, 'devices': [{'user': 'ally-1', 'name': 'ally', 'at': 3}]}, 'ai': {'on': True}}
    d.update(kw)
    return d


class HomeServer(Pair):
    program = 'hearth-home-server'
    fuzzy = ((r'\b1[6-9]\d{11}\b', '1111111111111'), (r'(\\*"id\\*": \\*")(?!aaaaaaaaaaa1|bbbbbbbbbbb2|ccccccccccc3)[0-9a-f]{12}', r'\1NEW'), (r'(?m)^  "[0-9a-f]{12}": \{', '  "NEW": {'),
             (r'"token": "[\w-]{24}"', '"token": "SECRET"'), (r'pbkdf2-sha256\$200000\$[0-9a-f]{32}\$[0-9a-f]{64}', 'HASH'), (r'broken-\d{8}-\d{6}', 'broken-WHEN'),
             (r'\d{4}-\d\d-\d\d \d\d:\d\d:\d\d', 'WHEN'), (r'settings-notified/[0-9a-f]{16}', 'settings-notified/ONE'),
             (r'"usage": \{"used": \d+, ', '"usage": {"used": 0, '))

    def one(self, rust, args, files, env, stdin, tools, setup, timeout):
        f = {'root-helper': HELPER, 'Games/a.txt': 'x', 'Videos/v.mkv': 'x', '.ssh/none': '', 'Work files/w': '', 'a%b/x': ''}
        f.update(files or {})

        def ready(home):
            os.chmod(os.path.join(home, 'root-helper'), 0o755)
            for base, _, names in os.walk(home):         # "~" in the files is this home
                for n in names:
                    p = os.path.join(base, n)
                    if n.endswith('.json'):
                        with open(p, encoding='utf-8', errors='surrogateescape') as h:
                            t = h.read()
                        with open(p, 'w', encoding='utf-8', errors='surrogateescape') as h:
                            h.write(t.replace('~/', home + '/'))
            if setup:
                setup(home)
        e = {'HEARTH_HOME_SERVER_ROOT': '~/root-helper'}
        for k in ('BACKUP_STATE', 'ALERT_STATE', 'SERVICES_STATE', 'SEEN_SYS', 'GUARD_STATE', 'APP_STATE'):
            e['HEARTH_HOME_SERVER_' + k] = '~/sys/%s.json' % k
        e.update(env or {})
        r, took = super().one(rust, args, f, e, stdin, TOOLS if tools is None else tools, ready, timeout)
        # The lock files: empty both ways, their permissions are each one's own.
        r['files'] = {k: ('lock',) if k.endswith('.lock') else v for k, v in r['files'].items()}
        for k in [k for k in r['files'] if k == 'root-helper' or k == 'bin' or k.startswith('bin/')]:
            del r['files'][k]
        return r, took

    def asked(self, r):
        return [json.loads(l) for l in r['files'].get('asked', ('', '', ''))[2].splitlines()]

    def run_all(self, commands, files, **kw):
        for c in commands:
            with self.subTest(' '.join(c)):
                self.same(*c, files=files, **kw)

    def test_status_and_quick(self):
        self.same('status', check=lambda r: self.assertTrue(self.json(r)['helper']))
        self.same('quick', check=lambda r: self.assertEqual(self.json(r)['ai'], {'on': False, 'state': 'off'}))
        state = {'sys/BACKUP_STATE.json': json.dumps({'jobs': {J: {'last': {'ok': False}, 'lastOk': 1700000000.5, 'waiting': 'game', 'count': 3}}}),
                 'sys/ALERT_STATE.json': json.dumps({'active': [{'text': 'Drive full ✓'}, 5, {}, {'text': 'b'}, {'text': 'c'}]}),
                 'sys/SERVICES_STATE.json': json.dumps({'paused': ['jellyfin', 'kokoro']}), 'sys/GUARD_STATE.json': '{"tripped": 4}',
                 'sys/SEEN_SYS.json': json.dumps({'commandCenter': {'at': 99999999999999, 'device': 'Zed'}}), STATE + 'home-server-seen.json': json.dumps({'camera': 5, 'ups': {'at': 7}})}
        on = settings(media={'on': True}, voices={'on': True}, studio={'on': True, 'pause': False}, links=[{'id': 'x', 'expires': 5}], showHidden=True)
        for tools in (TOOLS, NET):
            for env in ({}, {'RUNNING': 'hearth-ollama.service hearth-kokoro.service', 'SHOWS': 'ActiveState=active'}, {'FSTYPE': 'btrfs', 'UNITS': 'hearth-home-server-backup-now-%s.service' % J},
                        {'SHOWS': 'ActiveState=failed,Result=exit-code,ExecMainStatus=127'}, {'SHOWS': 'ActiveState=activating,SubState=auto-restart,ExecStart=/bin/false'}):
                f = dict(state, **{SET: json.dumps(on), 'Games/x': ''})
                self.same('status', files=f, env=env, tools=tools, check=lambda r: self.assertEqual(len(self.json(r)['shares']), 2))
                self.same('quick', files=f, env=env, tools=tools, check=lambda r: self.assertEqual(self.json(r)['backups']['failed'], ['Nightly']))
        self.same('ts-status', tools=NET, check=lambda r: self.assertEqual([p['name'] for p in self.json(r)['peers']], ['ally', 'Zed', 'phone']))
        self.same('ts-status')
        self.same('ts-ping', tools=NET, check=lambda r: self.assertEqual(self.json(r)['pings']['ally'], {'ms': 12, 'via': 'direct'}))

    def test_who_is_streaming(self):
        f = {'.config/nimbus/remote-desktop.json': '{"on": true}', '.config/sunshine/sunshine.conf': 'log_path = my.log\n', 'run/hearth-remote-desktop/session.json': '{"who": "Work laptop"}',
             '.config/sunshine/my.log': '[2026-11-05 09:00:02.000]: Info: CLIENT CONNECTED\n'}
        self.same('quick', files=f, env={'RUNNING': 'sunshine.service'}, check=lambda r: self.assertTrue(self.json(r)['remote']['streaming']))
        self.same('quick', files=f)

    def test_a_damaged_settings_file_is_never_replaced_by_defaults(self):
        good = json.dumps(settings())
        for f in ({SET: good[:80]}, {SET: '', SET + '.bak': good}, {SET: good[:80], SET + '.bak': good}, {SET: '[]'}):
            for c in (['quick'], ['set', 'lightMode', 'off'], ['seen', 'ups', 'x']):
                self.same(*c, files=f)
        r = self.same('set', 'tsOnly', 'on', files={SET: good[:80], SET + '.bak': good})
        self.assertEqual(json.loads(r['files'][SET][2])['shares'][0]['name'], 'Games')

    def test_every_setting(self):
        keys = {'on': ['lightMode', 'tsOnly', 'tsBoot', 'exitNode', 'taildropReceive', 'wakeFromAway', 'snapshots', 'showHidden', 'setupDone', 'showAdult', 'alertsOn', 'alertSmart',
                       'keepAwake', 'schedule', 'ups', 'night', 'powerHistory', 'receiveOn', 'mediaOn', 'mediaPause', 'aiOn', 'aiUnload', 'aiSmall', 'webOn', 'guardOn', 'picturesPause', 'colibriPause'],
                '30': ['keepHourly', 'keepDaily', 'ccDays', 'sleepIdle', 'spinDown'], '95': ['alertFullPct', 'keepWeekly'], '07:15': ['sleepAt', 'wakeAt'], '04:30': ['nightAt'],
                'home': ['mediaReach', 'webReach'], '500': ['guardLimit'], 'qwen3:14b': ['aiSmallModel']}
        for good, names in keys.items():
            for k in names:
                for v in (good, 'off' if good == 'on' else 'nonsense'):
                    with self.subTest('%s %s' % (k, v)):
                        self.same('set', k, v, files={SET: json.dumps(settings())}, tools=NET)
        for bad in (['nope', 'on'], ['lightMode', 'yes'], ['ccDays', '0'], ['keepDaily', '91'], ['sleepAt', '24:00'], ['shares', 'on'], ['keep', '3']):
            r = self.same('set', *bad, files={SET: json.dumps(settings())})
            self.assertEqual((r['exit'], self.asked(r)), (1, []))
        self.same('quick-set', 'lightMode', 'off', check=lambda r: self.assertEqual(self.asked(r), []))
        self.same('set', 'exitNode', 'on', tools=NET, env={'TS_EXIT': '1'})

    def test_the_root_helper_says_no(self):
        for says in ('refused', 'no', 'noise'):
            for c in (['apply'], ['set', 'tsOnly', 'on'], ['drives'], ['share-remove', A], ['person-add', 'sam'], ['backup-remove', J]):
                self.same(*c, files={SET: json.dumps(settings())}, env={'ROOT_SAYS': says, 'HEARTH_INPUT': 'made-up words'}, check=lambda r: self.assertIn('asked', r['files']))
        self.same('apply', env={'HEARTH_HOME_SERVER_ROOT': '/nowhere'}, check=lambda r: self.assertIn('next Hearth OS update', r['out']))

    def test_shares(self):
        f = {SET: json.dumps(settings()), 'Media/.secret/x': '', 'games/y': ''}
        self.run_all([['share-add', '~/Videos'], ['share-add', '~/Videos', 'My films'], ['share-add', '~/Games'], ['share-add', '~/games'], ['share-add', '~/Videos', 'games'], ['share-add', '~/Videos', 'a/b'],
                      ['share-add', '~/a%b'], ['share-add', '~/.ssh'], ['share-add', '~/Media/.secret'], ['share-add', '/etc'], ['share-add', '/'], ['share-add', '~'], ['share-add', 'Videos'], ['share-add', '~/nothing'],
                      ['share-whole', 'home'], ['share-whole', 'home', 'home'], ['share-whole', 'system', 'system'], ['share-whole', 'system', 'system', 'system-sure'], ['share-whole', 'drive', '/mnt'],
                      ['share-set', A, 'write', 'off'], ['share-set', A, 'write', 'on'], ['share-set', A, 'reach', 'tailscale'], ['share-set', A, 'name', 'ünused'], ['share-set', A, 'name', 'New name'],
                      ['share-set', B, 'on', 'on'], ['share-set', 'dddddd', 'on', 'on'], ['share-set', '../x', 'on', 'on'], ['share-set', A, 'users', 'x'], ['share-remove', A], ['share-remove', 'dddddd'],
                      ['candidates'], ['snapshots', A], ['snapshots', 'dddddd']], f, tools=NET)
        for whole, c in (('home', []), ('home', ['home-write']), ('system', ['home-write'])):
            s = settings(shares=[{'id': A, 'name': 'W', 'path': '~', 'whole': whole, 'confirm': ['home']}])
            self.same('share-set', A, 'write', 'on', *c, files={SET: json.dumps(s)})

    def test_people(self):
        self.run_all([['person-add', 'sam'], ['person-add', 'mia'], ['person-add', 'Sam!'], ['person-password', 'mia'], ['person-password', 'nobody'], ['person-remove', 'mia'], ['person-remove', 'nobody'],
                      ['person-access', 'mia', A, 'write'], ['person-access', 'mia', A, 'read'], ['person-access', 'mia', A, 'none'], ['person-access', 'leo', B, 'write'], ['person-access', 'mia', A, 'all'],
                      ['person-folder', 'mia', 'on'], ['person-folder', 'mia', 'on', '/mnt/big'], ['person-folder', 'leo', 'off'], ['person-quota', 'mia', '50'], ['person-quota', 'leo', '50'], ['person-quota', 'mia', '-1']],
                     {SET: json.dumps(settings())}, env={'HEARTH_INPUT': 'made-up words\nmore'})
        self.same('person-add', 'sam', env={'HEARTH_INPUT': 'short'}, check=lambda r: self.assertEqual(self.asked(r), []))

    def test_passwords_go_only_to_the_root_helper(self):
        for c in (['smb-password'], ['person-add', 'sam'], ['person-password', 'mia'], ['backup-password', J], ['web-password']):
            r = self.same(*c, files={SET: json.dumps(settings())}, env={'HEARTH_INPUT': 'made-up words'})
            self.assertEqual(r['exit'], 0)
            for name, v in r['files'].items():
                if name != 'asked':
                    self.assertNotIn('made-up words', str(v), name)
            self.assertNotIn('made-up words', r['out'] + r['err'])
            for a in self.asked(r):
                if a[0] == 'pkexec':
                    self.assertNotIn('made-up words', json.dumps(a))
        self.assertEqual(r['files'][STATE + 'home-server-web.json'][1], '0o600')

    def test_backups_and_devices(self):
        self.run_all([['backup-set', J, 'on', 'off'], ['backup-set', J, 'on', 'on'], ['backup-set', J, 'every', 'weekly'], ['backup-set', J, 'every', 'x'], ['backup-set', J, 'at', '05:30'], ['backup-set', J, 'day', '7'],
                      ['backup-set', J, 'keepDaily', '9'], ['backup-set', J, 'keepDaily', '7'], ['backup-set', J, 'keepMonthly', '121'], ['backup-set', J, 'name', 'x/y'], ['backup-set', J, 'target', 'x'], ['backup-set', 'x', 'on', 'on'],
                      ['backup-share', J, A, 'off'], ['backup-share', J, B, 'on'], ['backup-remove', J], ['backup-now', J], ['backup-snapshots', J], ['backup-restore', J, 'abc', '/x'], ['backup-targets'],
                      ['receive-path', '~/Videos'], ['receive-path', '/etc'], ['receive-add', 'My  Ally!!'], ['receive-add', '™'], ['receive-remove', 'ally-1'], ['receive-remove', 'x'],
                      ['alert-peer', 'zed', 'on'], ['alert-peer', 'zed', 'off'], ['alert-peer', '-x', 'on'], ['alerts-test'], ['ups-status'], ['drives'], ['format-plan', '/dev/sdz'], ['ts-start'], ['ts-logout'],
                      ['svc-fix', 'ollama'], ['guard-reset'], ['seen', 'camera', 'Porch'], ['seen', 'x'], ['resume', 'on'], ['resume', 'off']], {SET: json.dumps(settings())}, tools=NET)
        self.same('format', env={'HEARTH_INPUT': '{"device": "/dev/sdz", "dryRun": true}'}, check=lambda r: self.assertEqual(len([a for a in self.asked(r) if a[0] == 'root']), 1))

    def test_logs(self):
        for env in ({'JOURNAL': 'a line\\n\\n-- No entries --\\nanother\\n'}, {}, {'JOURNAL': 'Hint: You are not seeing messages\\n', 'JOURNAL_EXIT': '1'}):
            for app in ('ollama', 'kokoro', 'jellyfin', 'other'):
                self.same('svc-log', app, env=env)

    def test_links_and_drop_off(self):
        f = {SET: json.dumps(settings(links=[{'id': 'l1', 'path': '~/Games', 'label': 'Games', 'on': True}])), STATE + 'home-server-links.json': '{"l1": {"token": "t"}}', 'Games/.hid/x': ''}
        for req in ({'path': '~/Games/a.txt'}, {'path': '~/Games', 'days': 30, 'max': 5, 'for': 'M<ia>"\n', 'password': 'made-up'}, {'path': '~/Games', 'days': 0}, {'path': '~/Games', 'days': 2}, {'path': '~/Games', 'max': 1001},
                    {'path': '~/Games', 'password': 'abc'}, {'path': '~/Videos'}, {'path': '~/Games/.hid/x'}, {'path': '~/Games/../Videos'}, {'path': ''}, {}, []):
            with self.subTest(str(req)):
                r = self.same('link-add', files=f, env={'HEARTH_INPUT': json.dumps(req)})
                self.assertNotIn('made-up', str(r['files']) + r['out'])
        self.run_all([['link-remove', 'l1'], ['link-remove', 'x'], ['dropoff', 'on'], ['dropoff', 'off'], ['dropoff-path', '~/Videos'], ['dropoff-path', '~/.ssh']], f)

    def test_what_stays_in_python_still_answers_and_no_app_is_touched(self):
        self.run_all([['set', 'picturesOn', 'on'], ['set', 'studioOn', 'on'], ['sync-status'], ['family'], ['nonsense'], [], ['backup-add'], ['fix', 'nope'], ['files-search', '']], {SET: json.dumps(settings())}, err=False)
        # Nothing the Rust one answers ever talks to Podman or Docker.
        for c in (['status'], ['quick'], ['apply'], ['set', 'aiOn', 'off'], ['set', 'mediaOn', 'on'], ['set', 'lightMode', 'off'], ['guard-reset']):
            r = self.same(*c, files={SET: json.dumps(settings(voices={'on': True}, pictures={'on': True}))})
            self.assertFalse([a for a in self.asked(r) if a[0] in ('podman', 'docker')], c)
            self.assertFalse([a for a in self.asked(r) if a[0] == 'systemctl' and re.search('stop|disable|restart|mask', str(a))], c)

    def crashed(self, *args, files=None, env=None):
        """Only the Rust one, in the build that breaks once the root helper has answered."""
        self.binary = CRASH_BIN
        try:
            r, took = self.one(True, args, files, dict(env or {}, HEARTH_HELPERS_CRASH='answer'), None, None, None, 60)
        finally:
            del self.binary
        self.assertTrue(took)
        self.assertIn('asked to, after the answer', r['err'], 'it never broke')
        return r, [a for a in self.asked(r) if a[0] == 'root']

    def test_a_crash_after_root_was_asked_never_does_it_twice(self):
        for c, stdin in ((['format'], '{"device": "/dev/sdz"}'), (['receive-add', 'ally'], ''), (['person-add', 'sam'], 'made-up words'), (['backup-remove', J], ''), (['apply'], ''),
                         (['share-remove', A], ''), (['set', 'tsOnly', 'on'], ''), (['guard-reset'], ''), (['backup-restore', J, 'abc', '/x'], '')):
            with self.subTest(' '.join(c)):
                r, root = self.crashed(*c, files={SET: json.dumps(settings())}, env={'HEARTH_INPUT': stdin})
                self.assertEqual(len(root), 1, 'root was asked again')
                self.assertNotIn('takes over', r['err'])
                self.assertEqual(r['out'], 'error: That stopped before it finished. Look at the page again to see what was done before you try again\n')
                self.assertNotEqual(r['exit'], 0)
        # One that only looks is simply answered by the Python one.
        r, root = self.crashed('drives')
        self.assertEqual((r['exit'], len(root)), (0, 2))
        self.assertIn('takes over', r['err'])
        self.assertTrue(self.json(r)['ok'])


if __name__ == '__main__':
    unittest.main()
