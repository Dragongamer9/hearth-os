"""Tests for Hearth Pilot's Game Mode backend (hosts/decky-hearth-pilot/main.py). No Decky, no Hearth Pilot: a stand-in
`decky` module, a fake home and runtime folder, and a made-up hearth-pilot that records what it was asked."""
import sys
sys.dont_write_bytecode = True
import asyncio
import importlib.util
import json
import os
import pathlib
import socket
import stat
import tempfile
import types
import unittest

HERE = pathlib.Path(__file__).resolve().parents[1]


def load(tmp):
    fake = types.ModuleType('decky')
    fake.DECKY_USER_HOME = os.path.join(tmp, 'home')
    fake.DECKY_PLUGIN_SETTINGS_DIR = os.path.join(tmp, 'settings')
    fake.logger = types.SimpleNamespace(info=lambda m: None)
    sys.modules['decky'] = fake
    spec = importlib.util.spec_from_file_location('hearth_pilot_main', HERE / 'main.py')
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def write(p, data):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, 'w', encoding='utf-8') as f:
        f.write(data if isinstance(data, str) else json.dumps(data))


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.run_dir = os.path.join(self.tmp, 'run')
        os.makedirs(self.run_dir)
        self.env = dict(os.environ)
        os.environ['XDG_RUNTIME_DIR'] = self.run_dir
        os.environ['PATH'] = '/usr/bin:/bin'
        self.m = load(self.tmp)
        self.m.PART = os.path.join(self.tmp, 'no-hearth-part')
        self.home = os.path.join(self.tmp, 'home')

    def tearDown(self):
        os.environ.clear()
        os.environ.update(self.env)

    def fake_pilot(self, code=0, err=''):
        """A hearth-pilot in ~/.local/bin (where the Store's copy is linked) that writes its arguments down."""
        p = os.path.join(self.home, '.local', 'bin', 'hearth-pilot')
        self.calls = os.path.join(self.tmp, 'calls')
        write(p, '#!/bin/sh\necho "$*" >> "%s"\necho "LD=$LD_LIBRARY_PATH" >> "%s"\n%sexit %d\n'
              % (self.calls, self.calls, ('echo "%s" >&2\n' % err) if err else '', code))
        os.chmod(p, os.stat(p).st_mode | stat.S_IEXEC)
        return p

    def asked(self):
        try:
            return [l.strip() for l in open(self.calls) if not l.startswith('LD=')]
        except OSError:
            return []

    def go(self, coro):
        return asyncio.run(coro)


class Finding(Base):
    def test_nothing_installed_says_so_and_never_fails(self):
        self.assertIsNone(self.m.find())
        s = self.m.state(live=False)
        self.assertFalse(s['have'])
        r = self.m.call(['talk'])
        self.assertFalse(r['ok'])
        self.assertIn('Hearth Store', r['why'])

    def test_the_store_copy_in_local_bin_is_found(self):
        p = self.fake_pilot()
        self.assertEqual(self.m.find(), p)
        self.assertTrue(self.m.state(live=False)['have'])

    def test_hearth_part_is_asked_first(self):
        p = self.fake_pilot()
        part = os.path.join(self.tmp, 'hearth-part')
        write(part, '#!/bin/sh\necho "%s"\n' % p)
        os.chmod(part, 0o755)
        self.m.PART = part
        seen = []

        def run(cmd, **kw):
            seen.append(cmd)
            import subprocess
            return subprocess.run(cmd, **kw)
        self.assertEqual(self.m.find(run=run), p)
        self.assertEqual(seen[0][1:], ['path', 'hearth-pilot', self.m.BUILT_IN])


class Doing(Base):
    def test_talk_say_stop_and_answer_go_to_hearth_pilot(self):
        self.fake_pilot()
        P = self.m.Plugin()
        self.assertTrue(self.go(P.talk())['ok'])
        self.assertTrue(self.go(P.say('  Grab the coins\non this level  '))['ok'])
        self.assertTrue(self.go(P.stop())['ok'])
        self.assertTrue(self.go(P.answer(True))['ok'])
        self.assertTrue(self.go(P.answer('yes'))['ok'])   # only a real true is a yes
        self.assertEqual(self.asked(), ['talk', 'do Grab the coins on this level', 'stop', 'answer yes', 'answer no'])

    def test_nothing_said_runs_nothing_and_long_words_are_cut(self):
        self.fake_pilot()
        P = self.m.Plugin()
        self.assertFalse(self.go(P.say('   '))['ok'])
        self.go(P.say('a' * 1000))
        self.assertEqual(self.asked(), ['do ' + 'a' * self.m.MAX_SAY])

    def test_a_failure_comes_back_in_plain_words(self):
        self.fake_pilot(code=1, err="hearth-pilot: Hearth Pilot didn't start in time. Try again in a moment.")
        r = self.m.call(['talk'])
        self.assertFalse(r['ok'])
        self.assertEqual(r['why'], "Hearth Pilot didn't start in time. Try again in a moment.")

    def test_deckys_library_path_is_not_passed_on(self):
        self.fake_pilot()
        os.environ['LD_LIBRARY_PATH'] = '/decky/lib'
        os.environ['LD_LIBRARY_PATH_ORIG'] = ''
        self.m.call(['stop'])
        self.assertIn('LD=', [l.strip() for l in open(self.calls)])

    def test_loading_starts_hearth_pilot_only_when_installed_and_the_chord_is_on(self):
        self.m.hearth_only.status = lambda log, name: {'ok': True}

        async def later(d):
            return None
        self.m.hearth_only.mark_loaded_later = later
        self.go(self.m.Plugin()._main())              # not installed: nothing runs, nothing fails
        self.fake_pilot()
        write(os.path.join(self.home, '.config', 'nimbus', 'pilot.json'), {'padChord': False})
        self.go(self.m.Plugin()._main())
        self.assertEqual(self.asked(), [])
        write(os.path.join(self.home, '.config', 'nimbus', 'pilot.json'), {'padChord': True})
        self.go(self.m.Plugin()._main())
        self.assertEqual(self.asked(), ['wake'])

    def test_off_hearth_os_nothing_starts(self):
        self.fake_pilot()
        self.m.hearth_only.status = lambda log, name: {'ok': False}
        self.go(self.m.Plugin()._main())
        self.assertEqual(self.asked(), [])


class Showing(Base):
    def test_last_is_what_it_did_with_the_time_and_no_ai(self):
        h = {'jobs': [{'at': 5, 'did': 'Opened Steam', 'secs': 1.2},
                      {'at': 9, 'did': 'Set brightness 40 %, fan Quiet', 'secs': 0.3, 'noAi': True},
                      {'at': 7, 'did': 'Older', 'secs': 3}]}
        write(os.path.join(self.home, '.local', 'share', 'hearth', 'pilot', 'history.json'), h)
        self.assertEqual(self.m.state(exe='x', live=False)['last'], 'Set brightness 40 %, fan Quiet · 0.3 s · no AI')

    def test_times_read_like_people_say_them(self):
        self.assertEqual([self.m.secs(x) for x in (0.3, 2.0, 4.25, 42.4, 300, -1, 'x')], ['0.3 s', '2 s', '4.2 s', '42 s', '5 min', '', ''])

    def test_a_damaged_history_or_settings_file_is_left_alone_and_shows_nothing(self):
        hp = os.path.join(self.home, '.local', 'share', 'hearth', 'pilot', 'history.json')
        pp = os.path.join(self.home, '.config', 'nimbus', 'pilot.json')
        write(hp, '{nope')
        write(pp, '[1,')
        s = self.m.state(exe='x', live=False)
        self.assertEqual((s['last'], s['speed'], s['chord']), ('', 'Balanced', True))
        self.assertEqual(open(hp).read(), '{nope')
        self.assertEqual(open(pp).read(), '[1,')

    def test_speed_comes_from_hearth_pilots_settings(self):
        write(os.path.join(self.home, '.config', 'nimbus', 'pilot.json'), {'speed': 'fastest', 'padChord': False})
        s = self.m.state(exe='x', live=False)
        self.assertEqual((s['speed'], s['chord']), ('Fastest', False))

    def test_what_its_doing_is_read_only_while_it_answers(self):
        now = {'phase': 'asking', 'heard': 'delete the old clips', 'said': '', 'step': 'Found 12 clips',
               'ask': {'question': 'Delete 12 clips for good?', 'detail': '4.1 GB', 'yes': 'Delete', 'no': 'Keep them'}, 'playing': False}
        write(os.path.join(self.run_dir, 'hearth-pilot-now.json'), now)
        self.assertEqual(self.m.state(exe='x', live=False)['now']['phase'], 'idle', 'a left-over file isn\'t the real state')
        s = self.m.state(exe='x', live=True)['now']
        self.assertEqual(s['phase'], 'asking')
        self.assertEqual(s['ask']['yes'], 'Delete')

    def test_odd_now_files_read_as_idle(self):
        for v in ([], {'phase': 'flying'}, {'phase': 'asking', 'ask': 'yes'}):
            c = self.m.clean_now(v)
            self.assertIn(c['phase'], ('idle', 'asking'))
            self.assertIsNone(c['ask'])

    def test_running_is_checked_on_the_socket(self):
        path = os.path.join(self.run_dir, 'hearth-pilot.sock')
        self.assertFalse(self.m.running(path))
        srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        srv.bind(path)
        srv.listen(1)
        try:
            self.assertTrue(self.m.running(path))
        finally:
            srv.close()


if __name__ == '__main__':
    unittest.main()
