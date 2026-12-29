"""Hearth from scratch's own small programs (os-bases/scratch/programs/handy) say things in the words Hearth's helpers read, every program a
control starts is there or the control says it isn't (qt/programs.list), and hibernating isn't offered where it can't be brought back."""
import contextlib
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
sys.dont_write_bytecode = True


def load(path):
    sys.path.insert(0, str(SHELL))
    name = path.name.replace('-', '_')
    spec = importlib.util.spec_from_loader(name, importlib.machinery.SourceFileLoader(name, str(path)))
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


class Programs(unittest.TestCase):
    def test_the_login_screen_never_runs_with_its_input_closed(self):
        """labwc closes it for the program it's for (-S). A login screen like that hands what was typed to nobody: the pipe it opens is number 0."""
        with tempfile.TemporaryDirectory() as d:
            wm = pathlib.Path(d) / 'labwc'
            wm.write_text('#!/usr/bin/env python3\nimport os, shlex, sys\na = shlex.split(sys.argv[sys.argv.index("-S") + 1])\nos.close(0)\nos.execvp(a[0], a)\n')
            wm.chmod(0o755)
            p = subprocess.run(['sh', str(ROOT / 'os-bases/scratch/session/hearth-stage'), '-s', '-d', '--', 'readlink', '/proc/self/fd/0'], capture_output=True, text=True,
                               stdin=subprocess.PIPE, env=dict(os.environ, PATH=d + ':' + os.environ['PATH']))
            self.assertEqual(p.stdout.strip(), '/dev/null', p.stderr)

    def test_a_broken_virtual_card_is_known_by_qemus_own_words_only(self):
        sys.path.insert(0, str(ROOT / 'os-bases/scratch/session'))
        import pc
        with tempfile.TemporaryDirectory() as d, contextlib.chdir(d):
            it = mock.Mock(tag='x')
            self.assertEqual(pc.Pc.card_broke(it), '')
            pathlib.Path('qemu-x.log').write_text('MESA-LOADER: failed to retrieve device information\nvirtio_input_hid_handle_status: unknown type 20\n')
            self.assertEqual(pc.Pc.card_broke(it), '')
            with open('qemu-x.log', 'a') as f:
                f.write('qemu-system-x86_64: egl: eglMakeCurrent failed: EGL_BAD_ACCESS\n')
            self.assertIn('EGL_BAD_ACCESS', pc.Pc.card_broke(it))

    @unittest.skipUnless(shutil.which('node'), 'no node here')
    def test_what_is_picked_in_the_power_menu_stays_picked_when_rows_come_late(self):
        """Hibernate and Restart into firmware setup are asked for as the menu opens: Shut down, picked before the answer, was another row after it."""
        t = (SHELL / 'PowerMenu.qml').read_text()
        body = t[t.index('    function nowCan(o) {'):t.index('    function open() {')]
        self.assertIn('root.nowCan(o)', t)
        js = """let can = {}, sel = 0; const rows = c => ["Lock", "Sleep", ...(c.hibernate ? ["Hibernate"] : []), "Restart", ...(c.firmware ? ["Firmware"] : []), "Shut down"].map(label => ({ label }));
        const g = globalThis; Object.defineProperty(g, "items", { get: () => rows(can) });
        %s
        for (const [from, name] of [[0, "Lock"], [3, "Shut down"]]) { can = {}; sel = from; nowCan({ hibernate: true, firmware: true }); if (items[sel].label !== name) throw name + " became " + items[sel].label; }""" % body
        p = subprocess.run(['node', '-e', js], capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr[-400:])

    def test_a_virtual_pc_that_never_answers_says_what_can_be_known(self):
        sys.path.insert(0, str(ROOT / 'os-bases/scratch/session'))
        import pc
        with tempfile.TemporaryDirectory() as d, contextlib.chdir(d), mock.patch.object(pc, 'say') as say, mock.patch.object(pc.time, 'sleep'):
            it = mock.Mock(tag='x', heard=b'')
            it.p.poll.return_value = None
            it.answers.return_value = False
            it.silent = lambda: pc.Pc.silent(it)
            it.monitor.side_effect = lambda w, *_: {'info status': 'info status\r\nVM status: paused (io-error)\r\n', 'info registers': 'RIP=ffffffff81000000 RFL=0 II=0 A20=1 SMM=0 HLT=1'}.get(w, '')
            pathlib.Path('console-x.log').write_text('the last thing the kernel said\n')      # (and no qemu-x.log: the rest is still told)
            it.console.return_value = ''
            self.assertFalse(pc.Pc.listen(it))
            t = [c.args[0] for c in say.call_args_list]
            self.assertTrue(all(x.startswith('WRONG start, ') and len(x) < 460 for x in t), t)
            for w in ('paused (io-error)', 'the last thing the kernel said', 'nothing was ever heard', 'RIP ffffffff81000000, HLT 1', 'MB of disk free', 'not known'):
                self.assertIn(w, ' '.join(t))
            it.picture.assert_not_called()      # (it asks the system inside, for minutes)

    def test_every_program_is_there_or_explained(self):
        p = subprocess.run([sys.executable, str(ROOT / 'os-bases/scratch/qt/programs.py'), str(ROOT), 'check'], capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)

    def test_the_check_really_fails(self):
        """A control whose words went, a stand-in that isn't there, the old "missing", and a program nobody put on the list."""
        m = load(ROOT / 'os-bases/scratch/qt/programs.py')
        known = {'a': 'says hosts/linux/desktop/shell/SetPrinters.qml "these words are nowhere"', 'b': 'other nothing-here', 'c': 'missing something', 'd': 'have',
                 'e': 'other d', 'f': 'hidden no/such/file "x"', 'g': 'elsewhere', 'h': 'elsewhere KDE'}
        self.assertEqual([w.split(':')[0] for w in m.wrong(str(ROOT), known)], ['a', 'b', 'c', 'f', 'g'])
        with tempfile.TemporaryDirectory() as d:
            q = pathlib.Path(d) / 'hosts/linux/desktop/shell'
            q.mkdir(parents=True)
            (q / 'X.qml').write_text('Process { command: ["brand-new-tool", "x"] }')
            r = pathlib.Path(d) / 'hosts/hearth-ui/apps/files/src'
            r.mkdir(parents=True)
            (r / 'x.rs').write_text('fn a() { Command::new("another-tool"); }\n#[cfg(test)]\nmod t { fn b() { Command::new("only-in-a-test"); } }')
            self.assertEqual(sorted(m.programs(d)), ['another-tool', 'brand-new-tool'])


class Words(unittest.TestCase):
    """The same words handy's own tests check on the Rust side."""

    def test_thunderbolt(self):
        t = load(SHELL / 'hearth-thunderbolt')
        text = (' ● CalDigit, Inc. TS4\n   ├─ type:          peripheral\n   ├─ name:          TS4\n   ├─ vendor:        CalDigit, Inc.\n   ├─ uuid:          d0010000-0070-6508-a26b-0c0820c0e007\n'
                '   ├─ generation:    USB4\n   ├─ status:        connected\n   └─ stored:        no\n\n'
                ' ● Razer Case\n   ├─ type:          peripheral\n   ├─ name:          Case\n   ├─ vendor:        Razer\n   ├─ uuid:          aaaaaaaa-0000-0000-0000-000000000000\n'
                '   ├─ generation:    \n   ├─ status:        disconnected\n   └─ stored:        2026-12-26\n      ├─ policy:     auto\n      └─ key:        no\n\n')
        a, b = t.parse_list(text)
        self.assertEqual((a['name'], a['connected'], a['authorized'], a['stored'], a['generation']), ('TS4', True, False, False, 'USB4'))
        self.assertEqual((b['name'], b['connected'], b['stored'], b['policy']), ('Case', False, True, 'auto'))
        self.assertEqual(t.parse_security(' ● domain0\n   └─ security:     user\n'), 'user')

    def test_screens_and_scanners_and_usb(self):
        s = load(SHELL / 'hearth-screens')
        text = 'Display 1\n   I2C bus:          /dev/i2c-7\n   DRM connector:    card1-DP-1\nInvalid display\n   I2C bus:          /dev/i2c-3\n   DRM connector:    card1-HDMI-A-1\n   DDC communication failed: x\n'
        self.assertEqual(s.parse_ddc_detect(text), {'DP-1': 7})
        self.assertEqual(s.parse_vcp('VCP 10 C 40 80\n'), (40, 80))
        q = load(SHELL / 'hearth-printq')
        self.assertEqual(q.parse_scanners("device `escl:http://192.168.1.5:80/eSCL' is a HP OfficeJet 9010 on the network\n"), [{'device': 'escl:http://192.168.1.5:80/eSCL', 'name': 'HP OfficeJet 9010 on the network'}])
        c = load(SHELL / 'hearth-scan')
        o = c.parse_options("\nAll options specific to device `x':\n  Scan mode:\n    --source Flatbed|ADF|ADF Duplex [Flatbed]\n    --mode Color|Gray [Color]\n    --resolution 75|300dpi [75]\n")
        self.assertEqual(o, {'sources': ['Flatbed', 'ADF', 'ADF Duplex'], 'modes': ['Color', 'Gray'], 'resolutions': [75, 300], 'feeder': True})
        u = load(SHELL / 'hearth-usbdev')
        self.assertEqual(u.parse_guard('1004: block id 046d:c52b serial "" name "Logitech, Inc. Unifying Receiver" via-port "1-2"\n'),
                         [{'id': '1004', 'target': 'block', 'vp': '046d:c52b', 'name': 'Logitech, Inc. Unifying Receiver'}])

    def test_memory_slots(self):
        h = load(ROOT / 'os/system_files/usr/libexec/nimbus/hearth-hwset')
        b = 'Memory Device\n\tSize: %s\n\tLocator: DIMM_A1\n\tType: %s\n\tSpeed: 6400 MT/s\n\tManufacturer: Kingston\n\tConfigured Memory Speed: %s\n\n'
        self.assertEqual(h.parse_dmidecode_memory(b % ('32 GB', 'DDR5', '6000 MT/s') + b % ('No Module Installed', 'Unknown', 'Unknown')), {'slots': 2, 'used': 1, 'speed': 6000, 'type': 'DDR5'})


class Hibernate(unittest.TestCase):
    def test_a_system_that_cant_says_why_and_never_offers_it(self):
        p = load(SHELL / 'hearth-powerset')
        with tempfile.TemporaryDirectory() as d:
            for f, t in (('proc/meminfo', 'MemTotal: 16000000 kB\nMemAvailable: 8000000 kB\n'), ('proc/swaps', 'Filename\n/var/swap/x file 17000000 0 -2\n'), ('sys/power/state', 'freeze mem disk\n'), ('no', 'It can\'t.\n')):
                q = pathlib.Path(d) / f
                q.parent.mkdir(parents=True, exist_ok=True)
                q.write_text(t)
            self.assertTrue(p.hibernate_check(d + '/sys', d + '/proc', can='yes')['can'])
            with mock.patch.object(p, 'NEVER', d + '/no'):
                r = p.hibernate_check(d + '/sys', d + '/proc', can='yes')
                self.assertEqual((r['can'], r['why']), (False, "It can't."))
                self.assertFalse(p.hybrid_check(r, d + '/sys', can='yes')['can'])
            m = load(ROOT / 'os/system_files/usr/libexec/nimbus/hearth-memory')
            with mock.patch.dict(os.environ, {'HEARTH_NO_HIBERNATE': d + '/no'}):
                self.assertEqual(m.no_hibernate(), "It can't.")
            with mock.patch.dict(os.environ, {'HEARTH_NO_HIBERNATE': d + '/nowhere'}):
                self.assertEqual(m.no_hibernate(), '')


class KeyboardLights(unittest.TestCase):
    def test_openrgb_from_flathub_counts(self):
        k = load(SHELL / 'hearth-kbd-lights')
        with tempfile.TemporaryDirectory() as d:
            f = pathlib.Path(d) / 'flatpak'
            f.write_text('#!/bin/sh\necho "$@" >> %s/asked\ncase "$*" in *list-devices*) printf "0: Board\\n  Type: Motherboard\\n1: Keys\\n  Type: Keyboard\\n" ;; esac\n' % d)
            f.chmod(0o755)
            with mock.patch.dict(os.environ, {'PATH': d + ':/bin'}), mock.patch.object(k, 'switched_on', return_value=True), mock.patch('builtins.print') as said:
                self.assertEqual(k.status()['way'], 'openrgb')
                k.apply('#1a9fff')
            self.assertEqual(json.loads(said.call_args[0][0]), {'ok': True, 'way': 'openrgb', 'wrote': 1})
            self.assertIn('run --command=openrgb org.openrgb.OpenRGB --device 1 --mode static --color 1a9fff', (pathlib.Path(d) / 'asked').read_text())
            with mock.patch.dict(os.environ, {'PATH': d + '/none'}):
                self.assertEqual(k.openrgb(), [])


if __name__ == '__main__':
    unittest.main()
