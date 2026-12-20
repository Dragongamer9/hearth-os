"""Hearth Memory's root half (hosts/hearth-ui/apps/memory/system/hearth-memory-root; checklist
docs/mockups/checklists/hearth-memory.md): the card tier's nbd answers, its sizes and safety checks, the graphics limit's
ranges and start-up options, the boot menu's "Hearth OS (memory as before)" and its one-start trial, GRUB's
environment block, and settings that are never saved over a file that failed to read (red flag 9)."""
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SYSDIR = ROOT / 'hosts/hearth-ui/apps/memory/system'
HELPER = SYSDIR / 'hearth-memory-root'
GIB = 1024 ** 3


def load(env):
    old = {k: os.environ.get(k) for k in env}
    os.environ.update(env)
    try:
        loader = importlib.machinery.SourceFileLoader('hearth_memory_root', str(HELPER))
        spec = importlib.util.spec_from_loader('hearth_memory_root', loader)
        m = importlib.util.module_from_spec(spec)
        loader.exec_module(m)
        return m
    finally:
        for k, v in old.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v


class Base(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.m = load({'HEARTH_MEMSYS_CONF': f'{self.d}/etc/memory-system.json', 'HEARTH_MEMSYS_STATE': f'{self.d}/state',
                       'HEARTH_MEMSYS_RUN': f'{self.d}/run', 'HEARTH_PROC': f'{self.d}/proc', 'HEARTH_SYS': f'{self.d}/sys',
                       'HEARTH_BOOT': f'{self.d}/boot', 'HEARTH_SYSROOT': f'{self.d}/sysroot'})
        os.environ['HEARTH_MEMSYS_NO_REMOUNT'] = '1'

    def tearDown(self):
        os.environ.pop('HEARTH_MEMSYS_NO_REMOUNT', None)
        shutil.rmtree(self.d, ignore_errors=True)

    def w(self, rel, text):
        p = pathlib.Path(self.d, rel)
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
        return p


class Nbd(Base):
    """The kernel's requests, answered from the card's memory (a fake card here)."""

    def ask(self, sock, typ, off, n, data=b'', handle=7):
        sock.sendall(self.m.REQ.pack(self.m.REQ_MAGIC, 0, typ, handle, off, n) + data)

    def reply(self, sock, n=0):
        hdr = b''
        while len(hdr) < 16:
            hdr += sock.recv(16 - len(hdr))
        magic, err, handle = self.m.REPLY.unpack(hdr)
        body = b''
        while len(body) < n:
            body += sock.recv(n - len(body))
        return magic, err, handle, body

    def test_written_then_read_back_exactly(self):
        card = self.m.Fake()
        size = 64 * 1024 * 1024
        card.alloc(size)
        a, b = socket.socketpair()
        data = os.urandom(8192)
        self.ask(b, self.m.CMD_WRITE, 4096 * 3, len(data), data)
        self.assertEqual(self.m.nbd_serve_one(a, card, size), self.m.CMD_WRITE)
        self.assertEqual(self.reply(b)[:3], (self.m.REPLY_MAGIC, 0, 7))
        self.ask(b, self.m.CMD_READ, 4096 * 3, len(data), handle=9)
        self.assertEqual(self.m.nbd_serve_one(a, card, size), self.m.CMD_READ)
        magic, err, handle, body = self.reply(b, len(data))
        self.assertEqual((magic, err, handle), (self.m.REPLY_MAGIC, 0, 9))
        self.assertEqual(body, data)

    def test_outside_the_device_is_refused_not_written(self):
        card = self.m.Fake()
        card.alloc(1024 * 1024)
        a, b = socket.socketpair()
        self.ask(b, self.m.CMD_WRITE, 1024 * 1024, 4096, b'x' * 4096)
        self.m.nbd_serve_one(a, card, 1024 * 1024)
        self.assertNotEqual(self.reply(b)[1], 0)
        # flush, trim and the goodbye
        self.ask(b, self.m.CMD_FLUSH, 0, 0)
        self.assertEqual(self.m.nbd_serve_one(a, card, 1024 * 1024), self.m.CMD_FLUSH)
        self.assertEqual(self.reply(b)[1], 0)
        self.ask(b, self.m.CMD_DISC, 0, 0)
        self.assertEqual(self.m.nbd_serve_one(a, card, 1024 * 1024), self.m.CMD_DISC)

    def test_a_card_that_stops_answering_raises(self):
        card = self.m.Fake()
        card.alloc(1024 * 1024)
        card.broken = True
        a, b = socket.socketpair()
        self.ask(b, self.m.CMD_READ, 0, 4096)
        with self.assertRaises(OSError):
            self.m.nbd_serve_one(a, card, 1024 * 1024)

    def test_request_layout_is_the_kernels(self):
        # 28 bytes: magic, flags, type, handle, from, len (include/uapi/linux/nbd.h struct nbd_request)
        self.assertEqual(self.m.REQ.size, 28)
        self.assertEqual(self.m.REPLY.size, 16)
        self.assertEqual((self.m.NBD_SET_SOCK, self.m.NBD_DO_IT, self.m.NBD_DISCONNECT), (0xab00, 0xab03, 0xab08))


class Safety(Base):
    def test_never_more_than_half_the_cards_spare_memory(self):
        self.assertEqual(self.m.tier_size(8, 10 * GIB), 5 * GIB // self.m.CHUNK * self.m.CHUNK)
        self.assertEqual(self.m.tier_size(4, 10 * GIB), 4 * GIB)
        self.assertEqual(self.m.tier_size(99, 40 * GIB), 8 * GIB)   # 8 GB at most
        self.assertEqual(self.m.tier_size(1, 40 * GIB), 2 * GIB)    # 2 GB at least
        self.assertLessEqual(self.m.tier_size(8, 3 * GIB), 3 * GIB // 2)

    def test_a_game_takes_the_cards_memory_back_first(self):
        card = self.m.Fake(free=8 * GIB)

        class W:
            game = True
        self.assertEqual(self.m.check(card, None, W()), 'game')

    def test_the_card_running_low_takes_it_back(self):
        self.assertEqual(self.m.check(self.m.Fake(free=1 * GIB), None, None), 'card')
        self.assertEqual(self.m.check(self.m.Fake(free=6 * GIB), None, None), '')

    def test_a_driver_hiccup_turns_it_off_and_says_why_without_changing_the_setting(self):
        self.m.save_conf({'card': {'on': True, 'gb': 4}})
        card = self.m.Fake()
        card.broken = True
        self.assertEqual(self.m.check(card, None, None), 'problem')
        self.assertTrue(self.m.paused())
        self.assertTrue(self.m.load_conf()['card']['on'], 'red flag 9: the setting itself never changes by itself')
        ev = self.m.events()
        self.assertIn('stopped borrowing', ev[0]['title'])
        self.assertIn('drive first', ev[0]['line'])

    def test_swap_priority_sits_between_zram_and_the_drive(self):
        # hearth-memory (the built-in helper) puts zram at 100 and the swap file at 10
        text = (ROOT / 'os/system_files/usr/libexec/nimbus/hearth-memory').read_text()
        self.assertIn('ZRAM_PRIO, SWAPFILE_PRIO = 100, 10', text)
        self.assertTrue(10 < self.m.CARD_PRIO < 100)

    def test_the_server_never_waits_on_memory(self):
        text = HELPER.read_text()
        for must in ('PR_SET_IO_FLUSHER', 'mlockall', 'oom_score_adj', "'-1000'"):
            self.assertIn(must, text)

    def test_nothing_goes_over_the_network(self):
        text = HELPER.read_text()
        for never in ('AF_INET', 'urllib', 'http.client', 'requests'):
            self.assertNotIn(never, text, never)


class Limit(Base):
    def gpu(self, card, vendor, vram=0, gtt=0, integrated=None):
        dev = f'sys/class/drm/{card}/device'
        self.w(f'{dev}/vendor', {'amd': '0x1002', 'nvidia': '0x10de', 'intel': '0x8086'}[vendor])
        if vram:
            self.w(f'{dev}/mem_info_vram_total', str(vram))
            self.w(f'{dev}/mem_info_gtt_total', str(gtt))
            if integrated is False:
                self.w(f'{dev}/mem_info_vram_vendor', 'samsung')

    def test_the_processor_keeps_4_gb_and_the_bios_slice_counts(self):
        g = {'vram': 4 * GIB}
        self.assertEqual(self.m.limit_range('apu', g, 16 * GIB), (2, 8))
        # an 8 GB device keeps 5
        self.assertEqual(self.m.limit_range('apu', {'vram': 1 * GIB}, 8 * GIB), (2, 2))
        self.assertEqual(self.m.limit_range('card', {'vram': 16 * GIB}, 32 * GIB), (2, 28))

    def test_kernel_options(self):
        self.assertEqual(self.m.mem_args(8), ['ttm.pages_limit=2097152', 'ttm.page_pool_size=2097152', 'amdgpu.gttsize=8192'])
        self.assertTrue(self.m.ours('amdgpu.gttsize=1') and not self.m.ours('amdgpu.ppfeaturemask=1'))

    def test_which_graphics(self):
        self.gpu('card0', 'amd', vram=512 * 1024 ** 2, gtt=8 * GIB)
        self.assertEqual(self.m.gtt_device()[0], 'apu')
        shutil.rmtree(f'{self.d}/sys')
        self.gpu('card0', 'nvidia')
        kind, why = self.m.gtt_device()
        self.assertIsNone(kind)
        self.assertIn("Nvidia's driver", why)
        shutil.rmtree(f'{self.d}/sys')
        self.gpu('card1', 'amd', vram=16 * GIB, gtt=16 * GIB, integrated=False)
        self.assertEqual(self.m.gtt_device()[0], 'card')

    def test_no_card_means_nothing_to_lend(self):
        self.gpu('card0', 'amd', vram=512 * 1024 ** 2, gtt=8 * GIB)
        ok, _b, why = self.m.card_support()
        self.assertFalse(ok)
        self.assertIn('no graphics card of its own', why)

    def test_unsupported_menu_says_why(self):
        self.gpu('card0', 'amd', vram=512 * 1024 ** 2, gtt=8 * GIB)
        st = self.m.limit_support(total=16 * GIB)
        self.assertFalse(st['supported'])
        self.assertIn('boot menu', st['why'])


ENTRY = """title Hearth OS 1.18 (ostree:0)
version 2
options root=UUID=abc rw ostree=/ostree/boot.1/hearth/aaaa/0 quiet ttm.pages_limit=2097152 ttm.page_pool_size=2097152 amdgpu.gttsize=8192
linux /ostree/hearth-aaaa/vmlinuz-6.12
initrd /ostree/hearth-aaaa/initramfs-6.12.img
"""
OLD = """title Hearth OS 1.17 (ostree:1)
version 1
options root=UUID=abc rw ostree=/ostree/boot.1/hearth/bbbb/0 quiet
linux /ostree/hearth-bbbb/vmlinuz-6.11
initrd /ostree/hearth-bbbb/initramfs-6.11.img
"""


class Boot(Base):
    def menu(self):
        self.w('boot/grub2/grub.cfg', '# bootupd\n')
        self.w('boot/grub2/hearth-bls.cfg', '# hearth-bls-grub\n')
        self.w('boot/loader/entries/ostree-2.conf', ENTRY)
        self.w('boot/loader/entries/ostree-1.conf', OLD)
        os.makedirs(f'{self.d}/sysroot/ostree/boot.1/hearth/aaaa/0', exist_ok=True)

    def test_the_newest_entry_first(self):
        self.menu()
        e = self.m.bls_entries()
        self.assertEqual([x['version'] for x in e], [2, 1])
        self.assertEqual(e[0]['initrd'], ['/ostree/hearth-aaaa/initramfs-6.12.img'])

    def test_memory_as_before_is_the_same_start_without_the_new_limit(self):
        self.menu()
        s = self.m.snippet(self.m.bls_entries()[0], ['amdgpu.gttsize=4096'])
        self.assertIn("menuentry 'Hearth OS (memory as before)'", s)
        line = [x for x in s.splitlines() if x.strip().startswith('linux ')][0]
        self.assertNotIn('ttm.pages_limit', line)
        self.assertIn('amdgpu.gttsize=4096', line)    # what was there before Hearth Memory, put back
        self.assertIn('ostree=/ostree/boot.1/hearth/aaaa/0', line)
        self.assertIn('if [ -f /ostree/hearth-aaaa/vmlinuz-6.12 ]', s)

    def test_the_ostree_path_that_really_exists(self):
        os.makedirs(f'{self.d}/sysroot/ostree/boot.0/hearth/aaaa/0')
        self.assertEqual(self.m.fix_ostree('a ostree=/ostree/boot.1/hearth/aaaa/0 b'), 'a ostree=/ostree/boot.0/hearth/aaaa/0 b')

    def test_one_start_that_fails_goes_back_by_itself_unless_the_guard_already_does(self):
        s = self.m.snippet(None, [])
        self.assertIn('set default=hearth-memory-before', s)
        self.assertIn('if [ "${hearth_go_back}" != "1" ]', s)
        self.assertIn('save_env hearth_mem hearth_mem_tries', s)
        self.assertNotIn('menuentry', s)

    @unittest.skipUnless(shutil.which('grub-script-check'), 'grub-script-check not installed')
    def test_grub_reads_it(self):
        self.menu()
        for s in (self.m.snippet(self.m.bls_entries()[0], []), self.m.snippet(None, []), self.m.custom_with_block('')):
            p = self.w('check.cfg', s)
            r = subprocess.run(['grub-script-check', str(p)], capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr + s)

    def test_custom_cfg_after_the_guard_and_only_once(self):
        guard = '### Hearth: automatic fallback (hearth-boot-guard) ###\nsource x\n### end Hearth fallback ###\n'
        t = self.m.custom_with_block(guard + "menuentry 'Windows' {}\n")
        self.assertLess(t.index('end Hearth fallback'), t.index('Hearth Memory'))
        self.assertLess(t.index('Hearth Memory'), t.index('Windows'))
        self.assertEqual(self.m.custom_with_block(t), t)

    def test_grub_environment_block(self):
        p = self.w('boot/grub2/grubenv', '')
        os.remove(p)
        self.m.write_env(str(p), {'hearth_tries': '1'})
        self.m.write_env(str(p), {'hearth_mem': 'trying', 'hearth_mem_tries': '0'})
        self.assertEqual(os.path.getsize(p), 1024)
        self.assertEqual(self.m.read_env(str(p)), {'hearth_tries': '1', 'hearth_mem': 'trying', 'hearth_mem_tries': '0'})
        self.m.write_env(str(p), {'hearth_mem': None})
        self.assertNotIn('hearth_mem', self.m.read_env(str(p)))
        self.assertEqual(self.m.read_env(str(p))['hearth_tries'], '1')

    def test_a_failed_start_takes_the_new_limit_out_and_says_so(self):
        self.menu()
        env = f'{self.d}/boot/grub2/grubenv'
        self.m.write_env(env, {'hearth_mem': 'failed', 'hearth_mem_tries': '0'})
        self.m.save_conf({'limit': {'gb': 8, 'before': []}})
        self.w('proc/cmdline', 'root=UUID=abc ostree=/ostree/boot.1/hearth/aaaa/0 quiet')
        calls = []
        self.m.kargs_edit = lambda d, a: calls.append((d, a))
        self.m.boot(wait=False)
        self.assertEqual(calls, [(['ttm.pages_limit=2097152', 'ttm.page_pool_size=2097152', 'amdgpu.gttsize=8192'], [])])
        c = self.m.load_conf()
        self.assertEqual(c['limit']['gb'], 0)
        self.assertEqual(c['limit']['failed']['gb'], 8)
        self.assertNotIn('hearth_mem', self.m.read_env(env))
        self.assertIn("didn't start", self.m.events()[0]['title'])

    def test_started_the_old_entry_by_hand_tries_again_next_time(self):
        self.menu()
        env = f'{self.d}/boot/grub2/grubenv'
        self.m.write_env(env, {'hearth_mem': 'trying', 'hearth_mem_tries': '1'})
        self.m.save_conf({'limit': {'gb': 8, 'before': []}})
        self.w('proc/cmdline', 'root=UUID=abc ostree=/ostree/boot.1/hearth/aaaa/0 quiet')
        self.m.boot(wait=False)
        self.assertEqual(self.m.read_env(env), {'hearth_mem': 'trying', 'hearth_mem_tries': '0'})

    def test_same_deployment_across_boot_0_and_1(self):
        self.assertTrue(self.m.same_deployment('/ostree/boot.0/hearth/aaaa/0', '/ostree/boot.1/hearth/aaaa/0'))
        self.assertFalse(self.m.same_deployment('/ostree/boot.0/hearth/aaaa/0', '/ostree/boot.0/hearth/bbbb/0'))


class Settings(Base):
    def test_merged_with_a_bak(self):
        self.m.save_conf({'card': {'on': True, 'gb': 4}})
        self.m.save_conf({'limit': {'gb': 8}})
        self.m.save_conf({'card': {'gb': 6}})
        c = self.m.load_conf()
        self.assertEqual(c['card'], {'on': True, 'gb': 6})
        self.assertEqual(c['limit'], {'gb': 8})
        self.assertTrue(os.path.exists(self.m.CONF + '.bak'))

    def test_never_saved_over_a_file_that_failed_to_read(self):
        p = self.w('etc/memory-system.json', '{"card": {"on": tr')
        with self.assertRaises(self.m.Broken):
            self.m.save_conf({'card': {'on': False}})
        self.assertEqual(p.read_text(), '{"card": {"on": tr')

    def test_status_reads_without_root_and_says_what_it_cant(self):
        st = self.m.status()
        self.assertTrue(st['ok'])
        self.assertFalse(st['card']['supported'])
        self.assertTrue(st['card']['why'])
        self.assertFalse(st['limit']['supported'])
        self.assertTrue(st['limit']['why'])

    def test_nvidia_driver_version(self):
        self.w('proc/driver/nvidia/version', 'NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  595.58.03  Release Build\n')
        self.assertEqual(self.m.nvidia_driver(), (595, 58))


class Package(unittest.TestCase):
    def test_units_and_rule(self):
        card = (SYSDIR / 'hearth-memory-card.service').read_text()
        self.assertIn('TimeoutStopSec=600', card)            # giving the memory back can take a while
        self.assertNotIn('Before=graphical', card)           # nothing waits for it (red flag 2)
        boot = (SYSDIR / 'hearth-memory-boot.service').read_text()
        self.assertIn('ExecStart=-', boot)                   # never fails a start
        rule = (SYSDIR / '49-hearth-memory-system.rules').read_text()
        self.assertIn('/usr/libexec/hearth-memory/hearth-memory-root', rule)
        self.assertIn('subject.isInGroup("wheel")', rule)
        main = (ROOT / 'hosts/hearth-ui/apps/memory/src/system.rs').read_text()
        for f in ('hearth-memory-root', 'hearth-memory-card.service', 'hearth-memory-boot.service', 'hearth-memory-boot-entry.path',
                  'hearth-memory-boot-entry.service', 'hearth-memory-sleep', '49-hearth-memory-system.rules', 'postinst.sh'):
            self.assertIn(f'system/{f}', main, f'{f} goes into the package')

    def test_postinst_never_restarts_and_never_turns_the_card_on(self):
        p = (SYSDIR / 'postinst.sh').read_text()
        self.assertNotIn('reboot', p)
        self.assertNotIn('enable hearth-memory-card', p)



class Forge(unittest.TestCase):
    """Hearth Forge follows "AI models may use both": off keeps each model whole on the card (only while Hearth Memory
    is on; a file it can't read changes nothing)."""

    def test_split_allowed(self):
        loader = importlib.machinery.SourceFileLoader('forge_runners', str(ROOT / 'hosts/hearth-ui/apps/forge/helper/forge_runners.py'))
        spec = importlib.util.spec_from_loader('forge_runners', loader)
        m = importlib.util.module_from_spec(spec)
        loader.exec_module(m)
        d = tempfile.mkdtemp()
        try:
            p = os.path.join(d, 'memory.json')
            self.assertTrue(m.split_allowed(p))
            for conf, want in (({'on': True, 'aiBoth': False}, False), ({'on': False, 'aiBoth': False}, True), ({'on': True}, True)):
                with open(p, 'w') as f:
                    json.dump(conf, f)
                self.assertEqual(m.split_allowed(p), want, conf)
            with open(p, 'w') as f:
                f.write('{broken')
            self.assertTrue(m.split_allowed(p))
        finally:
            shutil.rmtree(d)


class IthilHeavyWork(unittest.TestCase):
    """Send the heavy work instead › Ithil: Hearth's AI engines list (which her app reads) points her Ollama at Hearth
    Link's local address only while it's on, and puts it back after; nothing is written for nothing."""

    def run_engines(self, cfg, *args):
        env = dict(os.environ, XDG_CONFIG_HOME=cfg)
        return subprocess.run([sys.executable, '-I', str(ROOT / 'hosts/linux/desktop/shell/hearth_ai_engines.py')] + list(args), env=env, capture_output=True, text=True)

    def test_on_and_back(self):
        d = tempfile.mkdtemp()
        try:
            self.run_engines(d, 'set', 'heavyWork', 'chris-hearth')
            f = os.path.join(d, 'nimbus', 'ai-engines.json')
            j = json.load(open(f))
            o = j['engines'][0]
            self.assertEqual((o['baseUrl'], o['via'], o['localBaseUrl']), ('http://127.0.0.1:11435/v1', 'chris-hearth', 'http://127.0.0.1:11434/v1'))
            self.assertEqual(j['default'] if 'default' in j else 'ollama', 'ollama')
            self.run_engines(d, 'set', 'heavyWork', '')
            j = json.load(open(f))
            self.assertNotIn('heavyWork', j)
            self.assertEqual(j['engines'][0]['baseUrl'], 'http://127.0.0.1:11434/v1')
            self.assertIn('error', self.run_engines(d, 'set', 'heavyWork', '../x').stdout)
        finally:
            shutil.rmtree(d)

if __name__ == '__main__':
    unittest.main()
