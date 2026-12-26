"""hearth-stats, hearth-powerset, hearth-gputune, hearth-ptt and hearth-buttons, both ways, with stand-ins for what they ask."""
import json
import os
import signal
import socket
import subprocess
import threading
import time
import unittest

from pair import BIN, SHELL, Pair, command


class Powerset(Pair):
    program = 'hearth-powerset'
    MEM = 'MemTotal:       16000000 kB\nMemFree: 1000000 kB\nMemAvailable:    9000000 kB\n'
    SWAP = 'Filename Type Size Used Priority\n/dev/zram0 partition 8000000 100 100\n%s'
    env = {'HEARTH_POWERSET_SYS': '~/sys', 'HEARTH_POWERSET_PROC': '~/proc', 'HEARTH_POWERSET_ETC': '~/etc'}
    INHIBIT = {'type': 'a(ssssuu)', 'data': [[['sleep:idle', 'mpv', 'Playing é', 'block', 1000, 42], ['handle-lid-switch', 'x', 'y', 'block', 0, 1],
                                               ['sleep', 'NetworkManager', 'net', 'delay', 0, 7], ['shutdown:sleep', 'Updates', 'busy', 'block', 0, 99], ['short']]]}
    BUSCTL = '''#!/bin/sh
echo "$@" >> "$HOME/asked"
case "$*" in
  *ListInhibitors*) cat "$HOME/inhibit.json" ;;
  *CanHibernate*) echo 's "%s"' ;;
  *CanHybridSleep*) echo 's "%s"' ;;
  *GetHistory*) cat "$HOME/history.json" ;;
esac
exit %d
'''
    UPOWER = '''#!/bin/sh
[ "$1" = -e ] && { echo /org/freedesktop/UPower/devices/line_power_AC; echo /org/freedesktop/UPower/devices/battery_BAT0; echo /org/freedesktop/UPower/devices/battery_hidpp_1; exit; }
case "$2" in
  *BAT0) cat "$HOME/bat0" ;;
  *) printf '  power supply:         no\\n  percentage: 50%%\\n' ;;
esac
'''
    BAT = '''  native-path:          BAT0
  vendor:               ASUS
  model:                A32: long
  power supply:         yes
  updated:              Fri 26 Dec 2026 03:00:00 AM CST (5 seconds ago)
  battery
    present:             yes
    state:               discharging
    energy:              40.1 Wh
    energy-full:         %s
    energy-full-design:  80 Wh
    energy-rate:         11.25 W
    charge-cycles:       %s
    percentage:          87%%
    technology:          lithium-ion
'''

    def files(self, **more):
        f = {'proc/meminfo': self.MEM, 'proc/swaps': self.SWAP % '', 'sys/power/state': 'freeze mem disk\n', 'inhibit.json': json.dumps(self.INHIBIT), 'proc/42/comm': 'mpv-real\n',
             'bat0': self.BAT % ('70.5 Wh', '312')}
        f.update(more)
        return f

    def test_status(self):
        disk = self.SWAP % '/swapfile file 20000000 500000 -2\n'
        small = self.SWAP % '/swapfile file 5000000 0 -2\n'
        for name, files, can in (('no swap', {}, 'yes'), ('small', {'proc/swaps': small}, 'yes'), ('enough', {'proc/swaps': disk}, 'yes'), ('logind says no', {'proc/swaps': disk}, 'na'),
                                 ('lockdown', {'proc/swaps': disk, 'sys/kernel/security/lockdown': 'none [integrity] confidentiality\n'}, 'yes'), ('no disk', {'sys/power/state': 'freeze mem\n'}, 'yes'),
                                 ('no sleep', {'proc/swaps': disk, 'sys/power/state': 'disk\n'}, 'yes'), ('nothing at all', {'proc/meminfo': '', 'proc/swaps': '', 'sys/power/state': ''}, 'yes')):
            for code in (0, 1):
                with self.subTest(name, code=code):
                    self.same('status', env=self.env, files=self.files(**files), tools={'busctl': self.BUSCTL % (can, can, code), 'upower': self.UPOWER})
        r = self.same('status', env=self.env, files=self.files(**{'proc/swaps': disk}), tools={'busctl': self.BUSCTL % ('yes', 'yes', 0), 'upower': self.UPOWER})
        r = self.json(r)
        self.assertEqual((r['hibernate']['can'], r['hybrid']['can'], r['batteries'][0]['health'], r['batteries'][0]['cycles'], r['inhibitors'][0]['app']), (True, True, 88, 312, 'mpv-real'))
        self.assertEqual(len(r['batteries']), 1)
        self.same('status', env=self.env, files=self.files())     # no busctl or upower of ours: the system's, or none

    def test_batteries(self):
        for full, cycles in (('70 Wh', 'N/A'), ('0 Wh', '0'), ('', 'x'), ('80.0 Wh', '')):
            self.same('status', env=self.env, files=self.files(**{'bat0': self.BAT % (full, cycles), 'sys/class/power_supply/BAT0/cycle_count': '77\n'}),
                      tools={'busctl': self.BUSCTL % ('no', 'no', 0), 'upower': self.UPOWER})

    def test_the_lid(self):
        ours, theirs = 'etc/systemd/logind.conf.d/60-hearth-lid.conf', 'etc/systemd/logind.conf.d/90-mine.conf'
        for f in ({ours: '[Login]\nHandleLidSwitch=lock\nHandleLidSwitchDocked=suspend\n'}, {theirs: '[Login]\n#HandleLidSwitch=x\nHandleLidSwitch = ignore\n[Other]\nHandleLidSwitch=no\n'},
                  {ours: '[Login]\nHandleLidSwitch=lock\n', theirs: '[Login]\nHandleLidSwitchExternalPower=ignore\n'}, {'etc/systemd/logind.conf': '[Login]\nHandleLidSwitch=poweroff\n'},
                  {'sys/class/input/input3/name': 'Lid Switch\n'}, {'proc/acpi/button/lid/LID0/state': 'open'}):
            self.same('status', env=self.env, files=self.files(**f), tools={'busctl': self.BUSCTL % ('no', 'no', 0), 'upower': '#!/bin/sh\nexit 1\n'})

    def test_the_checks_stand_in(self):
        pv = json.dumps({'hibernate': {'can': True, 'why': '', 'extra': 1}, 'hybrid': 'no'})
        for checks in ('1', '0'):
            for text in (pv, '{', '[]'):
                self.same('status', env=dict(self.env, HEARTH_CHECKS=checks), files=self.files(**{'run/hearth-powerset-preview.json': text}), tools={'busctl': self.BUSCTL % ('no', 'no', 0), 'upower': '#!/bin/sh\n'})

    def test_history(self):
        bat = '/org/freedesktop/UPower/devices/battery_BAT0'
        for js in ({'data': [[[200, 81.456, 2], [100, 80.125, 1], [0, 1, 1], [300, 5], 'x']]}, {'data': []}, {}):
            for code in (0, 1):
                self.same('history', bat, 'rate', '24', env=self.env, files={'history.json': json.dumps(js)}, tools={'busctl': self.BUSCTL % ('', '', code)})
        for a in (('nope', 'rate', '1'), (bat, 'x', '1'), (bat, 'rate', '0'), (bat, 'rate', '169'), (bat, 'rate', 'x'), (bat + '/..', 'charge', '1')):
            self.same('history', *a, env=self.env)
        self.same()
        self.same('history', bat)


class Lact:
    """A stand-in for LACT's daemon: one card, keeps its settings, notes what it was asked."""

    def __init__(self, home, stats, config, fail=()):
        self.stats, self.config, self.fail = stats, config, fail
        self.log = open(os.path.join(home, 'lact-asked'), 'w')
        self.s = socket.socket(socket.AF_UNIX)
        self.s.bind(os.path.join(home, 'lact.sock'))
        self.s.listen(4)
        self.t = threading.Thread(target=self.serve, daemon=True)
        self.t.start()

    def serve(self):
        while True:
            try:
                c, _ = self.s.accept()
            except OSError:
                return
            with c:
                b = b''
                while not b.endswith(b'\n'):
                    d = c.recv(65536)
                    if not d:
                        break
                    b += d
                if not b:
                    continue
                self.log.write(b.decode())
                self.log.flush()
                q = json.loads(b)
                if q['command'] in self.fail:
                    a = {'status': 'error', 'data': 'not on this card'}
                elif q['command'] == 'garbage':
                    a = None
                else:
                    a = {'status': 'ok', 'data': {'list_devices': [{'id': '1002:73BF', 'name': 'Radeon'}], 'device_stats': self.stats, 'get_gpu_config': self.config}.get(q['command'])}
                c.sendall((json.dumps(a) + '\n').encode())

    def close(self):
        try:
            self.s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        self.s.close()
        self.t.join(2)
        self.log.close()


class Gputune(Pair):
    program = 'hearth-gputune'
    env = {'HEARTH_LACT_SOCK': '~/lact.sock'}
    STATS = {'power': {'average': 120.4, 'current': None, 'cap_current': 220.0, 'cap_max': 250.0, 'cap_min': 100, 'cap_default': 220.0}, 'fan': {'speed_current': 1200, 'pwm_current': 100, 'speed_max': 3000},
             'clockspeed': {'voltage_offset': None}}

    def ask(self, *a, stats=None, config=None, fail=(), **kw):
        return self.same(*a, env=self.env, setup=lambda home: Lact(home, self.STATS if stats is None else stats, {} if config is None else config, fail).close, **kw)

    def test_without_lact(self):
        self.same('status', env=self.env, check=lambda r: self.assertFalse(self.json(r)['lact']))
        nv = '#!/bin/sh\necho "%s"\nexit %d\n'
        for t in (nv % ('55.61, 200.00, 42', 0), nv % ('[N/A], 200.00, [N/A]', 0), nv % ('1', 0), nv % ('1, 2, 3', 1)):
            self.same('status', env=self.env, tools={'nvidia-smi': t, 'lact': '#!/bin/sh\n'})

    def test_status(self):
        quiet = {'40': 0.2, '60': 0.3, '75': 0.5, '85': 0.75, '95': 1.0}
        for config in ({}, {'fan_control_enabled': True, 'fan_control_settings': {'curve': quiet}}, {'fan_control_enabled': True, 'fan_control_settings': {'curve': {'90': 1, '30': 0.255, '50': 35}}},
                       {'fan_control_enabled': True}, {'voltage_offset': -50}):
            self.ask('status', config=config)
        for power in ({}, {'cap_current': 180, 'cap_default': 220, 'cap_max': 250}, {'cap_current': 250, 'cap_default': 220, 'cap_max': 250}, {'cap_current': 220, 'cap_default': 220, 'cap_max': 220}, {'current': 30.5}):
            self.ask('status', stats={'power': power, 'fan': {}})
        for fail in (['list_devices'], ['device_stats'], ['get_gpu_config']):
            self.ask('status', fail=fail, check=lambda r: self.assertIn('error', self.json(r)))
        self.ask('status', stats={})

    def test_changes(self):
        config = {'power_cap': 200.0, 'fan_control_settings': {'mode': 'static', 'interval_ms': 900, 'curve': {}}, 'other': [1, {'a': None}]}
        for a in (('fan', 'auto'), ('fan', 'quiet'), ('fan', 'curve', '30:20, 60:33,90:100'), ('fan', 'curve', '60:33,30:20,60:40'), ('power', '200'), ('undervolt', '-50'), ('undervolt', '0'),
                  ('profile', 'quiet'), ('profile', 'balanced'), ('profile', 'max'), ('reset',)):
            for c in ({}, config):
                self.ask(*a, config=c, check=lambda r: self.assertEqual(r['out'], '{"ok": true}\n'))
            self.ask(*a, fail=['set_gpu_config'])
            self.ask(*a, fail=['confirm_pending_config'])
        self.ask('reset', fail=['reset_config'])
        self.ask('profile', 'max', stats={'power': {}})

    def test_wrong_use(self):
        for a in ((), ('nope',), ('fan',), ('fan', 'curve'), ('fan', 'curve', ''), ('fan', 'curve', '30:20'), ('fan', 'curve', '10:20,30:30'), ('fan', 'curve', '30:50,60:40'), ('fan', 'curve', '30:101,60:40'),
                  ('fan', 'curve', 'a:b,c:d'), ('power', '-5'), ('power', '12345'), ('undervolt', '50'), ('undervolt', '-301'), ('undervolt', '--5'), ('profile', 'x')):
            self.ask(*a, check=lambda r: self.assertNotEqual(r['exit'], 0))


class Stats(Pair):
    program = 'hearth-stats'

    def test_now(self):
        """The numbers move between two looks: the same ones are there, close to each other."""
        got = []
        for way in ('python', 'rust'):
            r = subprocess.run(command(self.program), env=dict(os.environ, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN), capture_output=True, text=True, timeout=20)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertEqual(len(r.stdout.splitlines()), 1)
            got.append(json.loads(r.stdout))
        a, b = got
        self.assertEqual([k for k in a if k != 'cpu'], [k for k in b if k != 'cpu'])
        self.assertEqual(a['ramTotal'], b['ramTotal'])
        self.assertLess(abs(a['ram'] - b['ram']), 1.5)
        for k in a:
            self.assertEqual(type(a[k]), type(b.get(k, a[k])), k)

    def test_fps(self):
        """MangoHud's log, wherever its settings put it."""
        for files, env in (({'.local/share/MangoHud/g.csv': 'fps,frametime\n60.4,1\n143.6,2\n'}, {}), ({'logs/a.csv': 'x\n59.5\n', '.config/MangoHud/MangoHud.conf': 'fps\n output_folder = ~/logs \n'}, {}),
                           ({'l2/a.csv': '30\n'}, {'MANGOHUD_CONFIG': 'x,output_folder=~/l2,y'}), ({'.local/share/MangoHud/g.csv': 'fps,frametime\n'}, {})):
            r = [self.one(rust, (), files, env, None, None, None, 20)[0] for rust in (False, True)]
            fps = [json.loads(x['out']).get('fps') for x in r]
            self.assertEqual(fps[0], fps[1])
            self.assertEqual(fps[1] is None, 'frametime\n' == files.get('.local/share/MangoHud/g.csv', '')[-10:])

    def test_watching(self):
        for way in ('python', 'rust'):
            p = subprocess.Popen(command(self.program) + ['--watch', '1'], env=dict(os.environ, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN), stdout=subprocess.PIPE, text=True)
            t = [(p.stdout.readline(), time.monotonic()) for _ in range(3)]
            p.terminate()
            p.wait(5)
            p.stdout.close()
            self.assertIn('ram', json.loads(t[2][0]))
            self.assertAlmostEqual(t[2][1] - t[0][1], 2.0, delta=0.6)


class Ptt(Pair):
    """Push to talk with a stand-in microphone (pactl) and Firebox: what the microphone was told, in order."""
    program = 'hearth-ptt'

    def test_keys_and_wrong_use(self):
        self.same('keys')
        self.same()
        self.same('run')
        self.same('run', 'nope')
        self.same('run', 'f13')
        self.same('run', 'f13', env={'HEARTH_WM': 'labwc'}, check=lambda r: self.assertEqual(r['exit'], 1))

    def talk(self, way, muted, left=None, kill=None):
        import shutil
        import tempfile
        home = tempfile.mkdtemp(prefix='hh-')
        firebox = subprocess.Popen(['sh', '-c', 'trap "echo reload >> %s/asked" HUP; while :; do sleep 0.02; done' % home])
        try:
            os.makedirs(home + '/bin')
            os.makedirs(home + '/run', 0o700)
            with open(home + '/bin/pactl', 'w') as f:
                f.write('#!/bin/sh\necho "$@" >> "$HOME/asked"\n[ "$1" = get-source-mute ] && echo "Mute: %s"\nexit 0\n' % muted)
            os.chmod(home + '/bin/pactl', 0o755)
            flag = home + '/run/hearth-ptt.json'
            if left is not None:
                with open(flag, 'w') as f:
                    f.write(left)
            env = {'PATH': home + '/bin:/usr/bin:/bin', 'HOME': home, 'XDG_RUNTIME_DIR': home + '/run', 'FIREBOX_KEY_PAIRS': '1', 'LABWC_PID': str(firebox.pid), 'HEARTH_WM': 'labwc',
                   'HEARTH_HELPERS': way, 'HEARTH_HELPERS_BIN': BIN, 'PYTHONDONTWRITEBYTECODE': '1', 'LANG': 'C.UTF-8'}
            p = subprocess.Popen(command(self.program) + ['run', 'f13'], env=env, stdout=subprocess.PIPE, text=True)

            def on(n=1):
                said = [p.stdout.readline() for _ in range(n)]
                self.assertEqual(said[-1], 'log: push to talk on F13\n')
                with open(flag) as f:
                    d = json.load(f)
                return d.pop('pid'), d

            def asked():
                with open(home + '/asked') as f:
                    return f.read().splitlines()
            pid, d = on()
            if kill:
                os.kill(pid, signal.SIGUSR1)                # talking when it dies
                time.sleep(0.3)
                os.kill(pid, signal.SIGKILL)
                t = time.monotonic()
                pid, again = on()
                self.assertEqual(again, d, 'the mute from before is still known')
                print('::notice title=hearth-ptt::killed while talking: the Python one muted the microphone %d ms later' % ((time.monotonic() - t) * 1000))
                self.assertEqual(asked()[-1], 'set-source-mute @DEFAULT_SOURCE@ 1')
            for s in (signal.SIGUSR1, signal.SIGUSR2):
                os.kill(pid, s)
                time.sleep(0.2)
            p.terminate()                                   # as Mantel stops it: the process it started
            rest = p.stdout.read()
            p.wait(25)
            p.stdout.close()
            time.sleep(0.3)                                 # the stand-in Firebox notes a reload a moment later
            a = asked()
            return d, rest, [x for x in a if x != 'reload'], a.count('reload'), os.path.exists(flag)
        finally:
            firebox.kill()
            firebox.wait()
            shutil.rmtree(home, ignore_errors=True)

    def test_talking(self):
        for muted, left in (('no', None), ('yes', None), ('no', '{"key": "f13", "pid": 1, "before": true}'), ('yes', '{broken')):
            a, b = (self.talk(w, muted, left) for w in ('python', 'rust'))
            self.assertEqual(a, b)
            self.assertEqual(b[3:], (2, False), 'the shortcut set and taken away')
            told = [x for x in b[2] if x.startswith('set-')]
            self.assertEqual([x[-1] for x in told[:3]], ['1', '0', '1'])
            self.assertEqual(told[-1][-1], '1' if (left and 'true' in left) or muted == 'yes' else '0', 'the mute it had')

    def test_killed_while_talking(self):
        d, rest, asked, _, left = self.talk('rust', 'no', kill=True)
        self.assertEqual((d['before'], asked[-1][-1], left), (False, '0', False))


class Buttons(Pair):
    program = 'hearth-buttons'

    def test_sleep(self):
        ctl = '#!/bin/sh\necho "$@" >> "$HOME/asked"\nexit %d\n'
        for a in (['sleep', 'Start', 'menu'], ['sleep']):
            for code in (0, 5):
                self.same(*a, tools={'systemctl': ctl % code}, check=lambda r: self.assertEqual((r['exit'], r['files']['asked'][2]), (code, 'suspend\n')))

    def test_it_ends_with_what_started_it(self):
        """However that ended (a Mantel that crashed): it and its keeper go too, and a new one ends what's left behind."""
        for way in ('python', 'rust'):
            r = subprocess.run(['python3', '-c', 'import subprocess,sys,time,os\np=subprocess.Popen([sys.argv[1]],stdout=subprocess.DEVNULL)\ntime.sleep(1)\nprint(p.pid)\n'
                                'kids=open("/proc/%d/task/%d/children"%(p.pid,p.pid)).read()\nprint(kids)\nsys.stdout.flush()\nos.kill(os.getpid(),9)', os.path.join(SHELL, self.program)],
                               env=dict(os.environ, HEARTH_HELPERS=way, HEARTH_HELPERS_BIN=BIN), capture_output=True, text=True, timeout=20)
            pids = [int(x) for x in r.stdout.split()]
            self.assertEqual(len(pids), 2 if way == 'rust' else 1)
            time.sleep(0.5)
            for pid in pids:
                try:
                    with open('/proc/%d/stat' % pid) as f:
                        self.assertEqual(f.read().rsplit(')', 1)[1].split()[0], 'Z')
                except FileNotFoundError:
                    pass


if __name__ == '__main__':
    unittest.main()
