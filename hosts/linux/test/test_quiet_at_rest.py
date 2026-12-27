"""What runs all the time does nothing it needn't (red flag 19; Dec 27, 2026: 3.1 % of a processor at rest on a slow PC)."""
import importlib.machinery
import importlib.util
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'


class AtRest(unittest.TestCase):
    def test_the_password_windows_watch_starts_no_programs(self):
        text = (SHELL / 'hearth-polkit-fallback').read_text()
        up = text[text.index('mantel_up() {'):text.index('classic_running()')]
        self.assertNotRegex(up, r'\$\(|`|\b(head|tr|cat|grep|sed)\b')
        with tempfile.TemporaryDirectory() as d:
            comm = pathlib.Path(d, 'mark')
            for said, want in (('', 1), ('x', 1), ('12a', 1), ('999999999', 1), ('$$', 1)):     # (the last: a shell, not Mantel)
                comm.write_text(said)
                r = subprocess.run(['sh', '-c', 'MARK="$1"; [ "$(cat "$1")" != \'$$\' ] || echo $$ > "$1"\n' + up + '\nmantel_up', 'sh', str(comm)])
                self.assertEqual(r.returncode, want, said)
            sleeper = pathlib.Path(d, 'quickshell')
            sleeper.write_bytes(pathlib.Path('/bin/sleep').read_bytes())
            sleeper.chmod(0o755)
            p = subprocess.Popen([str(sleeper), '30'] if 'coreutils' not in str(pathlib.Path('/bin/sleep').resolve()) else ['bash', '-c', 'echo quickshell > /proc/self/comm; read -t 30 x < <(sleep 30)'])
            try:
                for text in (str(p.pid), '%d\n' % p.pid):
                    comm.write_text(text)
                    for _ in range(20):
                        r = subprocess.run(['sh', '-c', 'MARK="$1"\n' + up + '\nmantel_up', 'sh', str(comm)]).returncode
                        if r == 0:
                            break
                        import time
                        time.sleep(0.05)
                    self.assertEqual(r, 0, 'Mantel is there')
            finally:
                p.kill()
                p.wait()

    def test_drives_are_asked_for_when_something_moved(self):
        path = str(SHELL / 'hearth-notifyd')
        loader = importlib.machinery.SourceFileLoader('hearth_notifyd', path)
        m = importlib.util.module_from_spec(importlib.util.spec_from_loader('hearth_notifyd', loader))
        loader.exec_module(m)
        hub, said, clock = m.Hub.__new__(m.Hub), {'/proc/partitions': 'a', '/proc/self/mountinfo': 'b'}, [100.0]
        with mock.patch.object(m, 'open', lambda p, mode='r': mock.mock_open(read_data=said[p].encode())(), create=True), mock.patch.object(m.time, 'monotonic', lambda: clock[0]):
            self.assertTrue(hub.drives_moved())
            clock[0] += 5
            self.assertFalse(hub.drives_moved())
            said['/proc/partitions'] = 'a stick'
            self.assertTrue(hub.drives_moved())
            said['/proc/self/mountinfo'] = 'opened'
            self.assertTrue(hub.drives_moved())
            clock[0] += 59
            self.assertFalse(hub.drives_moved())
            clock[0] += 2
            self.assertTrue(hub.drives_moved(), 'once a minute anyway')

    def test_the_lights_are_looked_for_every_five_seconds_and_read_each_time(self):
        loader = importlib.machinery.SourceFileLoader('hearth_notifyd2', str(SHELL / 'hearth-notifyd'))
        m = importlib.util.module_from_spec(importlib.util.spec_from_loader('hearth_notifyd2', loader))
        loader.exec_module(m)
        looked, clock, on = [], [50.0], ['0']
        with mock.patch.object(m.glob, 'glob', lambda p: looked.append(p) or ([p.replace('*', 'input3')] if 'caps' in p else [])), \
                mock.patch.object(m, 'open', lambda p: mock.mock_open(read_data=on[0])(), create=True), mock.patch.object(m.time, 'monotonic', lambda: clock[0]):
            self.assertEqual(m.leds(), (False, False, True))
            on[0], clock[0] = '1', 50.3
            self.assertEqual(m.leds(), (True, False, True), 'pressed: seen at the next look')
            self.assertEqual(len(looked), 2)
            clock[0] = 55.1
            m.leds()
            self.assertEqual(len(looked), 4, 'a keyboard plugged in is found')

    def test_the_mode_watch_slows_down_once_the_mode_works(self):
        text = (ROOT / 'hosts/linux/session/nimbus-session').read_text()
        w = text[text.index('switch_watch() {'):text.index('SWITCH_WATCH=$!')]
        self.assertTrue(re.search(r'\[ "\$up" = 1 \] && \[ "\$okd" = 1 \]; then sleep 2; i=\$\(\(i\+4\)\); else sleep 0\.5; i=\$\(\(i\+1\)\)', w))


if __name__ == '__main__':
    unittest.main()
