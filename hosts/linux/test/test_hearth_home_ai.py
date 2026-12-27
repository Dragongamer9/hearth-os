"""Tests for Settings › Home server › Services and AI: AI pictures (ComfyUI) and AI voices (Kokoro-FastAPI)
(docs/HOME-SERVER.md). Both are the owner's own user services, off until he turns them on, installed only when he asks
(ComfyUI: its release tag with the commit checked, a venv, PyTorch's CUDA 12.8 builds; Kokoro: its image by a pinned
digest in rootless Podman), reachable only on this PC and through Tailscale (they listen nowhere else, and their ports
are in Hearth's Tailscale-only rule while on), stopped while he plays when he chose that (Light mode; state, never a
setting), his own existing copies left alone until he takes them over (and given back as they were), removing keeps his
models (unless he confirms twice), pictures and workflows. The system's commands are replaced by recorders, and
everything patched here is put back after each test."""
import sys
sys.dont_write_bytecode = True
import json
import os
import subprocess
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_hearth_home_server import hh, hs, USER, ROOT, SHELL, UNITS  # noqa: E402
from test_hearth_home_server_3 import Stage3  # noqa: E402

COMMIT = hs.COMFY_COMMIT
DIGEST = 'sha256:' + 'ab' * 32


# ---------------------------------------------------------------------------------------------------- root's part

class RootPart(Stage3):
    def setUp(self):
        super().setUp()
        for k in ('getpw',):
            self.saved_fns.setdefault(k, getattr(hh, k))
        self.saved['USER_RUN'] = hh.USER_RUN
        self.rt = os.path.join(self.d, 'run-user')
        os.makedirs(os.path.join(self.rt, '1000'))
        open(os.path.join(self.rt, '1000', 'bus'), 'w').close()
        hh.USER_RUN = os.path.join(self.rt, '%d')
        hh.getpw = lambda n: type('P', (), {'pw_uid': 1000, 'pw_name': n, 'pw_dir': '/home/' + n})() if n == USER else None
        self.rec.tools.add('runuser')

    def plan(self, **kw):
        p = {'user': USER, 'lightMode': True, 'ai': {'on': False}, 'media': {'on': False},
             'pictures': {'on': True, 'pause': True}, 'voices': {'on': False}}
        p.update(kw)
        os.makedirs(os.path.dirname(hh.PLAN), exist_ok=True)
        with open(hh.PLAN, 'w') as f:
            f.write(json.dumps(p))

    def user_calls(self, action, unit):
        return [c for c in self.rec.calls if c[:1] == ['runuser'] and c[-2:] == [action, unit] or c[-3:] == [action, '--no-block', unit]]

    def test_their_ports_are_only_for_tailscale_and_this_pc_whenever_they_are_on(self):
        p = hh.services_plan({'pictures': {'on': True}, 'voices': {'on': True}}, USER)
        self.assertEqual(sorted(p['ports']['tcp']), [8188, 8880])
        self.assertEqual(p['pictures'], {'on': True, 'pause': True}, 'ComfyUI stops while you play by default (it holds VRAM)')
        self.assertEqual(p['voices'], {'on': True, 'pause': False}, 'Kokoro is CPU: keeps running unless you choose')
        self.assertEqual(hh.services_plan({}, USER)['ports'], {'tcp': [], 'udp': []}, 'off: no rule')
        hh.apply({'shares': [], 'pictures': {'on': True}})
        self.assertIn('tcp dport { 8188 } counter drop', open(hh.NFT_FILE).read())
        self.assertIn('iifname { "lo", "tailscale0", "hearth0" } accept', open(hh.NFT_FILE).read())
        plan = json.load(open(hh.PLAN))
        self.assertEqual(plan['pictures'], {'on': True, 'pause': True})
        self.assertEqual(plan['voices'], {'on': False, 'pause': False})
        hh.apply({'shares': []})
        self.assertFalse(os.path.exists(hh.NFT_FILE), 'off: its rule goes')

    def test_the_services_timer_runs_only_when_light_mode_has_something_to_stop(self):
        # 1.18 (Everything connects by itself): a service that's on needs the timer, so it comes back after a restart.
        hh.apply({'shares': [], 'voices': {'on': True}})
        self.assertIn(hh.SERVICES_TIMER, self.rec.enabled, 'voices that are on come back by themselves')
        hh.apply({'shares': []})
        self.assertNotIn(hh.SERVICES_TIMER, self.rec.enabled, 'nothing on: no timer')
        hh.apply({'shares': [], 'pictures': {'on': True}})
        self.assertIn(hh.SERVICES_TIMER, self.rec.enabled)
        hh.apply({'shares': [], 'pictures': {'on': True, 'pause': False}})
        self.assertIn(hh.SERVICES_TIMER, self.rec.enabled, 'pictures that are on come back by themselves too')

    def test_comfyui_stops_when_a_game_starts_and_starts_again_after(self):
        self.plan()
        hh.game_running = lambda: True
        r = hh.services_run(now=1000)
        stop = [c for c in self.rec.calls if c[:1] == ['runuser'] and 'stop' in c]
        self.assertEqual(len(stop), 1)
        self.assertEqual(stop[0][:4], ['runuser', '-u', USER, '--'], 'as you, through your own user manager')
        self.assertIn('XDG_RUNTIME_DIR=' + os.path.join(self.rt, '1000'), stop[0])
        self.assertEqual(stop[0][-4:], ['--user', 'stop', '--no-block', 'hearth-comfyui.service'])
        self.assertEqual(r['paused'], ['comfyui'])
        self.assertEqual(json.load(open(hh.SERVICES_STATE))['paused'], ['comfyui'], 'what was stopped is state')
        self.rec.calls.clear()
        hh.services_run(now=1060)
        self.assertFalse([c for c in self.rec.calls if 'stop' in c], 'stopped once')
        hh.game_running = lambda: False
        r = hh.services_run(now=1120)
        self.assertTrue([c for c in self.rec.calls if c[-3:] == ['start', '--no-block', 'hearth-comfyui.service']])
        self.assertEqual(r['paused'], [])

    def test_nothing_is_stopped_when_you_chose_otherwise_light_mode_is_off_or_jobs_are_let_through(self):
        hh.game_running = lambda: True
        self.plan(pictures={'on': True, 'pause': False}, voices={'on': True})
        hh.services_run(now=1)
        self.assertFalse([c for c in self.rec.calls if c[:1] == ['runuser']], 'pause off, voices default off: left alone')
        self.plan(lightMode=False)
        hh.user_settings = lambda home: {'lightMode': False}
        hh.services_run(now=2)
        self.assertFalse([c for c in self.rec.calls if 'stop' in c])
        hh.user_settings = lambda home: {}
        self.plan()
        hh.light_resumed = lambda now=None: True
        hh.services_run(now=3)
        self.assertFalse([c for c in self.rec.calls if 'stop' in c], 'Let paused jobs run now')

    def test_voices_stop_only_if_you_chose_it_and_turned_off_apps_are_not_started_again(self):
        self.plan(pictures={'on': False}, voices={'on': True, 'pause': True})
        hh.game_running = lambda: True
        hh.services_run(now=1)
        self.assertTrue([c for c in self.rec.calls if c[-3:] == ['stop', '--no-block', 'hearth-kokoro.service']])
        self.plan(pictures={'on': False}, voices={'on': False})
        hh.game_running = lambda: False
        self.rec.calls.clear()
        hh.services_run(now=2)
        self.assertFalse([c for c in self.rec.calls if 'start' in c], 'you turned it off meanwhile: stays off')

    def test_only_hearth_s_two_units_and_real_accounts(self):
        with self.assertRaises(hh.Fail):
            hh.user_systemctl(USER, 'stop', 'sshd.service')
        with self.assertRaises(hh.Fail):
            hh.user_systemctl(USER, 'enable', 'hearth-comfyui.service')
        self.assertEqual(hh.user_systemctl('root; rm -rf /', 'stop', 'hearth-comfyui.service')[0], 1)
        self.assertEqual(hh.user_systemctl('nobody2', 'stop', 'hearth-comfyui.service')[0], 1)
        os.remove(os.path.join(self.rt, '1000', 'bus'))
        self.rec.calls.clear()
        self.assertEqual(hh.user_systemctl(USER, 'stop', 'hearth-comfyui.service')[0], 1, 'no user manager: nothing runs')
        self.assertFalse(self.rec.calls)

    def test_the_command_center_using_ai_voices_is_noted(self):
        self.plan(pictures={'on': False}, voices={'on': True})
        hh.game_running = lambda: False
        orig = self.rec.run
        self.rec.tools.add('tailscale')

        def run(c, stdin=None, timeout=60):
            if c[:1] == ['ss']:
                return (0, 'ESTAB 0 0 100.64.20.18:8880 100.64.20.6:51234\n') if ':8880' in c[-1] else (0, '')
            if c[:3] == ['tailscale', 'status', '--json']:
                return 0, json.dumps({'Peer': {'a': {'HostName': 'Work-PC', 'TailscaleIPs': ['100.64.20.6']}}})
            return orig(c, stdin, timeout)
        hh.run = run
        hh.services_run(now=1_800_000_000)
        self.assertEqual(json.load(open(hh.SEEN_SYS))['commandCenter']['device'], 'Work-PC')


# ---------------------------------------------------------------------------------------------------- the Mantel helper

class Cmd:
    """Stands in for git, pip, podman and systemctl, and makes what they would have made."""

    def __init__(self, t):
        self.t = t
        self.calls = []
        self.commit = COMMIT
        self.dirty = ''
        self.ancestor = False
        self.images = set()
        self.owner_enabled = False
        self.owner_active = False
        self.kokoro_ps = ''
        self.torch = False
        self.image_check = 0          # podman unshare … image mount: 0 the files are there, 1 missing, 3 can't tell

    def __call__(self, args, timeout=60, cwd=None, env=None):
        self.calls.append(list(args))
        a = list(args)
        if a[:2] == ['git', 'clone']:
            d = a[-1]
            os.makedirs(os.path.join(d, 'comfy'))
            open(os.path.join(d, 'main.py'), 'w').write('# ComfyUI\n')
            open(os.path.join(d, 'requirements.txt'), 'w').write('torch\n')
            os.makedirs(os.path.join(d, '.git'))
            os.makedirs(os.path.join(d, 'models', 'checkpoints'))
            return 0, ''
        if a[:1] == ['git'] and 'rev-parse' in a:
            return 0, self.commit + '\n'
        if a[:1] == ['git'] and 'config' in a:
            return 0, 'https://github.com/comfyanonymous/ComfyUI.git\n'
        if a[:1] == ['git'] and 'status' in a:
            return 0, self.dirty
        if a[:1] == ['git'] and 'merge-base' in a:
            return (0 if self.ancestor else 1), ''
        if a[:1] == ['git'] and 'describe' in a:
            return 0, hs.COMFY_TAG + '\n'
        if a[:3] == ['/usr/bin/python3', '-m', 'venv']:
            os.makedirs(os.path.join(a[3], 'bin'))
            open(os.path.join(a[3], 'bin', 'python'), 'w').close()
            return 0, ''
        if len(a) > 3 and a[1:3] == ['-m', 'pip']:
            if 'show' in a:
                return (0 if self.torch else 1), ''
            if '--index-url' in a:
                self.torch = True
            return 0, ''
        if len(a) > 2 and a[1] == '-c' and 'torch' in a[2]:
            return 0, json.dumps({'torch': '2.9.0+cu128', 'cuda': True, 'gpu': 'NVIDIA GeForce RTX 5070'}) + '\n'
        if a[:2] == ['podman', 'pull']:
            self.images.add(a[2])
            return 0, ''
        if a[:3] == ['podman', 'image', 'exists']:
            return (0 if a[3] in self.images else 1), ''
        if a[:2] == ['podman', 'ps']:
            return 0, self.kokoro_ps
        if a[:2] == ['podman', 'unshare']:
            return self.image_check, ''
        if a[:2] == ['podman', 'rmi']:
            self.images.discard(a[-1])
            return 0, ''
        if a[:3] == ['systemctl', '--user', 'is-enabled']:
            return (0 if self.owner_enabled else 1), ''
        if a[:4] == ['systemctl', '--user', 'disable', '--now'] and a[-1] == 'comfyui.service':
            self.owner_enabled = self.owner_active = False
        if a[:4] == ['systemctl', '--user', 'enable', '--now'] and a[-1] == 'comfyui.service':
            self.owner_enabled = self.owner_active = True
        return 0, ''

    def ran(self, *prefix):
        return [c for c in self.calls if c[:len(prefix)] == list(prefix)]


class MantelAI(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        names = ('SETTINGS', 'APPLIED', 'SEEN', 'SEEN_SYS', 'SERVICES_STATE', 'APP_STATE', 'CONFIG_HOME', 'HOME_AI_STATE',
                 'KOKORO_DIGEST', 'KOKORO_TAG', 'me', 'apply_now', 'root', 'unit_active', 'cmd', 'have', 'free_gb', 'ts_ip4', 'http_json',
                 'hearth_me')
        self.saved = {k: getattr(hs, k) for k in names}
        self.addCleanup(lambda: [setattr(hs, k, v) for k, v in self.saved.items()])
        for k, v in (('SETTINGS', 'c/nimbus/home-server.json'), ('APPLIED', 's/applied.json'), ('SEEN', 's/seen.json'),
                     ('SEEN_SYS', 'sys/seen.json'), ('SERVICES_STATE', 'run/services.json'), ('APP_STATE', 'sys/apps.json'),
                     ('CONFIG_HOME', 'c'), ('HOME_AI_STATE', 's/home-ai.json')):
            setattr(hs, k, os.path.join(self.d, v))
        self.home = os.path.join(self.d, 'home')
        os.makedirs(self.home)
        hs.me = lambda: (USER, self.home)
        self.applied = []
        hs.apply_now = lambda data=None: self.applied.append(1) or {}
        hs.root = lambda args, stdin='': {'ok': True}
        self.active = set()
        hs.unit_active = lambda u, user=False: u in self.active
        self.c = Cmd(self)
        hs.cmd = self.c
        self.tools = {'git', 'podman', 'tailscale'}
        hs.have = lambda n: n in self.tools
        hs.free_gb = lambda p: 500
        hs.ts_ip4 = lambda: '100.64.20.11'
        hs.hearth_me = lambda: ('', '')
        hs.http_json = lambda m, u, b=None, timeout=5: None
        hs.KOKORO_DIGEST = DIGEST
        hs.KOKORO_TAG = 'v0.9.2'
        self.cd = os.path.join(self.home, 'ComfyUI')

    def settings(self):
        return json.load(open(hs.SETTINGS)) if os.path.exists(hs.SETTINGS) else {}

    def owner_unit(self, enabled=True):
        p = os.path.join(hs.CONFIG_HOME, 'systemd', 'user', 'comfyui.service')
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, 'w').write('[Service]\nExecStart=%s/venv/bin/python main.py --listen 100.64.20.11 --port 8188\n' % self.cd)
        self.c.owner_enabled = enabled
        if enabled:
            self.active.add('comfyui.service')

    def make_comfy(self, venv=True):
        os.makedirs(os.path.join(self.cd, 'comfy'))
        os.makedirs(os.path.join(self.cd, '.git'))
        open(os.path.join(self.cd, 'main.py'), 'w').write('x')
        open(os.path.join(self.cd, 'requirements.txt'), 'w').write('torch\n')
        for sub in ('models/checkpoints', 'output', 'input', 'user/default/workflows', 'custom_nodes/x'):
            os.makedirs(os.path.join(self.cd, sub))
        open(os.path.join(self.cd, 'models', 'checkpoints', 'illustrious.safetensors'), 'w').write('m')
        open(os.path.join(self.cd, 'output', 'ComfyUI_00001_.png'), 'w').write('p')
        if venv:
            os.makedirs(os.path.join(self.cd, 'venv', 'bin'))
            open(os.path.join(self.cd, 'venv', 'bin', 'python'), 'w').close()

    # ---- settings

    def test_both_are_off_by_default_and_each_switch_writes_only_its_own_key(self):
        d = hs.load()
        self.assertEqual(d['pictures'], {'on': False, 'pause': True})
        self.assertEqual(d['voices'], {'on': False, 'pause': False})
        self.assertFalse(os.path.exists(hs.SETTINGS), 'reading never writes')
        self.assertFalse(hs.set_key('picturesPause', 'on'), 'the default is what you have')
        self.assertFalse(hs.set_key('voicesOn', 'off'))
        self.assertFalse(os.path.exists(hs.SETTINGS))
        self.assertTrue(hs.set_key('voicesPause', 'on'))
        self.assertEqual(self.settings(), {'voices': {'pause': True}}, 'only that key, never the defaults')
        with self.assertRaises(hs.Fail):
            hs.set_key('picturesOn', 'yes')
        p = hs.apply_payload(hs.load())
        self.assertEqual((p['pictures']['on'], p['voices']['pause']), (False, True), 'root gets them for the rule and Light mode')

    def test_a_damaged_settings_file_never_gets_defaults_written_over_it(self):
        os.makedirs(os.path.dirname(hs.SETTINGS))
        with open(hs.SETTINGS, 'w') as f:
            f.write('{"pictures": {"on": tr')
        self.assertEqual(hs.load()['pictures'], {'on': False, 'pause': True}, 'defaults in memory only')
        self.assertEqual(open(hs.SETTINGS).read(), '{"pictures": {"on": tr', 'reading leaves the damaged file alone')
        hs.set_key('picturesPause', 'off')
        kept = [n for n in os.listdir(os.path.dirname(hs.SETTINGS)) if n.startswith('home-server.json.broken-')]
        self.assertGreaterEqual(len(kept), 1, 'the damaged copy is kept')
        self.assertEqual(json.load(open(hs.SETTINGS)), {'pictures': {'pause': False}}, 'only your change, never the defaults')

    def test_install_and_run_state_never_go_in_the_settings(self):
        hs.ai_state_set('comfyui', installing=True, progress=40)
        self.assertFalse(os.path.exists(hs.SETTINGS))
        self.assertEqual(hs.ai_state()['comfyui']['progress'], 40)

    # ---- where they listen

    def test_pip_takes_the_words_it_is_given(self):
        """"pip --progress-bar off install" stops with "no such option" before it does anything: AI pictures could never be got or updated
        (found Dec 26, 2026, the first time it was really tried). The real pip reads the real command line."""
        import sys
        said = []
        with mock.patch.object(hs, 'cmd', lambda a, t=0, cwd=None: said.append(a) or (0, '')):
            hs.pip('/x', ['install', '--index-url', 'https://x', 'torch'], 10)
            hs.pip('/x', ['show', 'torch'], 10)
        self.assertLess(said[0].index('install'), said[0].index('--progress-bar'))
        self.assertNotIn('--progress-bar', said[1])
        if subprocess.run([sys.executable, '-m', 'pip', '--version'], capture_output=True).returncode == 0:
            for a in said:
                r = subprocess.run([sys.executable] + a[1:] + ['--help'], capture_output=True, text=True)
                self.assertNotIn('no such option', r.stderr + r.stdout)

    def test_comfyui_listens_only_on_this_pc_and_its_tailscale_address(self):
        self.make_comfy()
        got = {}
        saved = hs.os.execv
        self.addCleanup(setattr, hs.os, 'execv', saved)
        cwd = os.getcwd()
        self.addCleanup(os.chdir, cwd)
        hs.os.execv = lambda p, argv: got.update(argv=argv)
        hs.ai_run('comfyui')
        a = got['argv']
        self.assertEqual(a[a.index('--listen') + 1], '127.0.0.1,100.64.20.11')
        self.assertEqual(a[a.index('--port') + 1], '8188')
        self.assertTrue(a[0].endswith('ComfyUI/venv/bin/python'))
        hs.ts_ip4 = lambda: ''
        hs.ai_run('comfyui')
        self.assertEqual(got['argv'][got['argv'].index('--listen') + 1], '127.0.0.1', 'no Tailscale: this PC only')
        self.assertNotIn('0.0.0.0', json.dumps(got))

    def test_on_the_hearth_network_with_no_tailscale_at_all(self):
        # The owner, Dec 11: everything on the Hearth network, connecting by itself. AI pictures and voices listen on
        # this PC's Hearth network address (and Tailscale's while it's there), and your devices get its .hearth name.
        hs.hearth_me = lambda: ('nvidia-pc.hearth', '10.77.4.9')
        self.assertEqual(hs.ai_listen(), ['127.0.0.1', '10.77.4.9', '100.64.20.11'])
        self.tools.discard('tailscale')
        hs.ts_ip4 = lambda: ''
        self.assertEqual(hs.ai_listen(), ['127.0.0.1', '10.77.4.9'])
        self.assertEqual(hs.ts_name_ip(), ('nvidia-pc.hearth', '10.77.4.9'))
        a = hs.kokoro_argv(hs.ai_listen())
        self.assertEqual([a[i + 1] for i, x in enumerate(a) if x == '-p'], ['127.0.0.1:8880:8880', '10.77.4.9:8880:8880'])
        hs.hearth_me = lambda: ('', '')
        self.assertEqual(hs.ai_listen(), ['127.0.0.1'], 'neither: this PC only')

    def test_your_devices_for_backups_and_sync_come_from_the_hearth_network(self):
        import hearth_net
        saved = (hearth_net.hearth_status, hearth_net.tailscale_status, hs.ts_status)
        self.addCleanup(lambda: (setattr(hearth_net, 'hearth_status', saved[0]), setattr(hearth_net, 'tailscale_status', saved[1]),
                                 setattr(hs, 'ts_status', saved[2])))
        hearth_net.hearth_status = lambda: {'running': True, 'host': 'nvidia-pc.hearth', 'address': '10.77.4.9',
                                            'peers': [{'name': 'ROG Ally', 'host': 'rog-ally.hearth', 'address': '10.77.8.1', 'connected': True}]}
        hearth_net.tailscale_status = lambda: {}
        hs.ts_status = lambda: {'installed': False}
        devs = hs.my_devices()
        self.assertEqual([(d['peer'], d['via'], d['address']) for d in devs], [('rog-ally.hearth', 'hearth', '10.77.8.1')])
        self.assertEqual(hs.peer_ips('rog-ally.hearth'), ['10.77.8.1'])
        self.assertEqual(hs.peer_ips('rog-ally.tail1234.ts.net'), ['10.77.8.1'], 'a sync saved with its Tailscale name finds it too')
        with self.assertRaises(hs.Fail):
            hs.peer_ips('someone-else')

    def test_kokoro_runs_only_by_its_pinned_digest_on_this_pc_and_tailscale(self):
        a = hs.kokoro_argv(hs.ai_listen())
        self.assertEqual(a[a.index('/usr/bin/bash') - 1], 'ghcr.io/remsky/kokoro-fastapi-cpu@' + DIGEST)
        self.assertEqual(a[-2:], ['/usr/bin/bash', '/app/entrypoint.sh'])
        self.assertNotIn('./entrypoint.sh', a)
        self.assertEqual(a[a.index('-e') + 1], 'DOWNLOAD_MODEL=false')
        self.assertIn('--pull=never', a, 'never downloads at start')
        self.assertIn('--cap-drop=all', a)
        self.assertIn('no-new-privileges', a)
        ports = [a[i + 1] for i, x in enumerate(a) if x == '-p']
        self.assertEqual(ports, ['127.0.0.1:8880:8880', '100.64.20.11:8880:8880'])
        self.assertNotIn('0.0.0.0', ' '.join(a))
        hs.KOKORO_DIGEST = 'latest'
        with self.assertRaises(hs.Fail):
            hs.ai_run('kokoro')
        with self.assertRaises(hs.Fail):
            hs.ai_run('anything')

    def test_kokoro_stops_after_a_few_quick_failures_and_settings_says_why(self):
        # chris-hearth: the container is created and removed at once, exit 127, and systemd starts it again every 30s.
        ran = []
        saved_exec, saved_show = hs.kokoro_exec, hs.unit_show
        self.addCleanup(setattr, hs, 'kokoro_exec', saved_exec)
        self.addCleanup(setattr, hs, 'unit_show', saved_show)
        hs.kokoro_exec = lambda argv: ran.append(list(argv)) or 127
        hs.unit_show = lambda unit, user=False: {}
        for _ in range(hs.KOKORO_GIVE_UP - 1):
            with self.assertRaises(SystemExit) as cm:
                hs.ai_run('kokoro')
            self.assertEqual(cm.exception.code, 127)
        stopped = hs.ai_run('kokoro')
        self.assertEqual(stopped['reason'], "the voice program couldn't be started")
        self.assertEqual(len(ran), hs.KOKORO_GIVE_UP)
        self.assertEqual(ran[0][-2:], ['/usr/bin/bash', '/app/entrypoint.sh'])
        again = hs.ai_run('kokoro')
        self.assertTrue(again['stopped'])
        self.assertEqual(len(ran), hs.KOKORO_GIVE_UP, 'once it has given up it does not start the container again')
        self.assertEqual(hs.main(['x', 'ai-run', 'kokoro']), 0)
        st = hs.ai_state()['kokoro']
        self.assertTrue(st['stopped'])
        self.assertNotIn('stopReason', json.dumps(self.settings()), 'the stop is state, never a setting')
        # A failure from a while ago does not count toward the next few.
        hs.kokoro_clear_stop()
        hs.ai_state_set('kokoro', quickFails=2, quickAt=int(time.time()) - hs.KOKORO_FAIL_WINDOW - 5)
        with self.assertRaises(SystemExit):
            hs.ai_run('kokoro')
        self.assertFalse(hs.kokoro_gave_up())
        self.assertEqual(hs.ai_state()['kokoro']['quickFails'], 1)
        # One that stayed up resets the count, so a later crash may be tried again.
        self.assertEqual(hs.kokoro_finish(1, hs.KOKORO_QUICK_SEC)[0], 'retry')
        self.assertEqual(hs.ai_state()['kokoro']['quickFails'], 0)
        # Settings says so on the service and on Home server's overview. Try again starts it once more.
        hs.kokoro_clear_stop()
        for _ in range(hs.KOKORO_GIVE_UP):
            try:
                hs.ai_run('kokoro')
            except SystemExit:
                pass
        data = hs.load()
        data['voices'] = dict(data['voices'], on=True)
        self.c.images.add(hs.kokoro_ref())
        view = hs.home_ai_view(data)['voices']
        self.assertTrue(view['installed'])
        self.assertTrue(view['failing'])
        self.assertEqual(view['failReason'], "the voice program couldn't be started")
        row = hs.voices_row(True, False)
        self.assertTrue(row['failing'])
        self.assertEqual(row['failReason'], view['failReason'])
        self.assertFalse(hs.voices_row(True, True)['failing'], 'paused while you play is not a failure')
        saved_wait = hs.KOKORO_TRY_WAIT
        self.addCleanup(setattr, hs, 'KOKORO_TRY_WAIT', saved_wait)
        hs.KOKORO_TRY_WAIT = 0
        self.active.add('hearth-kokoro.service')
        self.assertEqual(hs.kokoro_try_again()['restarted'], True)
        self.assertFalse(hs.kokoro_gave_up())
        self.assertTrue(self.c.ran('systemctl', '--user', 'reset-failed', 'hearth-kokoro.service'))
        self.assertTrue(self.c.ran('systemctl', '--user', 'restart', 'hearth-kokoro.service'))
        svc = (SHELL / 'SetHomeServices.qml').read_text()
        self.assertIn('fixSvc("kokoro"', svc)
        self.assertIn('AI voices are on, but failing to start', svc)
        self.assertIn('The AI voices', (SHELL / 'SetHomeServer.qml').read_text())

    def _kokoro_fails(self, code, err):
        saved_exec, saved_show, saved_wait, saved_job = hs.kokoro_exec, hs.unit_show, hs.KOKORO_TRY_WAIT, hs.start_job
        self.addCleanup(setattr, hs, 'kokoro_exec', saved_exec)
        self.addCleanup(setattr, hs, 'unit_show', saved_show)
        self.addCleanup(setattr, hs, 'KOKORO_TRY_WAIT', saved_wait)
        self.addCleanup(setattr, hs, 'start_job', saved_job)
        hs.KOKORO_TRY_WAIT = 0
        self.jobs = []
        hs.start_job = lambda name, args: self.jobs.append((name, list(args))) or {'started': True}
        ran = []
        hs.kokoro_exec = lambda argv: ran.append(list(argv)) or (code, err)
        hs.unit_show = lambda unit, user=False: {}
        self.c.images.add(hs.kokoro_ref())
        out = None
        for _ in range(hs.KOKORO_GIVE_UP + 2):
            try:
                out = hs.ai_run('kokoro')
            except SystemExit as e:
                self.assertEqual(e.code, code if 0 < code < 256 else 1)
        self.assertEqual(len(ran), hs.KOKORO_GIVE_UP, 'never more than a few tries: no loop eating the CPU')
        self.assertTrue(out['stopped'])
        return out

    def test_kokoro_damaged_image_is_named_and_try_again_downloads_it_again(self):
        # chris-hearth, Dec 14 (log 2G2V): with the full paths it still exited 127 three times and stopped. crun says
        # files the image has aren't there: the copy on this PC is damaged. Settings says so; Try again pulls it again.
        self.c.image_check = 1
        out = self._kokoro_fails(127, 'Error: crun: executable file `/usr/bin/bash` not found: No such file or directory: '
                                      'OCI runtime attempted to invoke a command that was not found')
        self.assertEqual(out['reason'], hs.KOKORO_DAMAGED)
        self.assertTrue(self.c.ran('podman', 'unshare', 'sh', '-c'), 'the image is looked at, read only')
        st = hs.ai_state()['kokoro']
        self.assertIn('executable file', st['lastDetail'])
        data = hs.load()
        data['voices'] = dict(data['voices'], on=True)
        view = hs.home_ai_view(data)['voices']
        self.assertTrue(view['failing'])
        self.assertIn('Try again downloads it again', view['failReason'])
        r = hs.kokoro_try_again()
        self.assertTrue(r['reinstalling'])
        self.assertEqual(self.jobs, [('kokoro', ['voices-job'])])
        self.assertTrue(self.c.ran('podman', 'rmi', '--force', hs.kokoro_ref()))
        self.assertFalse(hs.kokoro_gave_up(), 'a new try after the download')
        self.assertFalse(self.c.ran('podman', 'pull', 'latest'))
        # Both Settings apps show the reason with Try again and Show log (red flags 18, 20).
        rs = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/hs/services.rs').read_text()
        self.assertIn('failing_rows(p, st, voi, "kokoro", "AI voices")', rs)
        self.assertIn('On, but failing to start: {}", s(voi, "failReason")', rs)
        self.assertIn('{{note|{label} is running again', rs, 'Try again says what it did (downloading again)')
        self.assertIn('(r && r.note) ||', (SHELL / 'SetHomeServices.qml').read_text())

    def test_kokoro_reasons_are_plain_words_for_each_cause(self):
        self.c.images.add(hs.kokoro_ref())
        self.assertIn('port 8880 is already used', hs.kokoro_reason(125, 'Error: rootlessport listen tcp 127.0.0.1:8880: bind: address already in use'))
        self.assertEqual(hs.kokoro_reason(125, 'Error: ghcr.io/remsky/kokoro-fastapi-cpu@sha256:x: image not known'), hs.KOKORO_MISSING)
        self.assertIn('/etc/subuid', hs.kokoro_reason(125, 'cannot set up namespace using "/usr/bin/newuidmap"'))
        self.assertEqual(hs.kokoro_reason(137, ''), 'it was stopped from outside (out of memory, or something ended it)')
        self.c.image_check = 0
        self.assertEqual(hs.kokoro_reason(127, ''), "the voice program couldn't be started")
        self.c.image_check = 3
        self.assertEqual(hs.kokoro_reason(127, ''), "the voice program couldn't be started", "can't tell: no guess")
        for code in (1, 125, 126, 127, 137):
            self.assertNotIn(str(code), hs.kokoro_reason(code, ''), 'no raw codes (red flag 20)')

    def test_kokoro_try_again_says_running_only_when_it_stays_up(self):
        self.c.images.add(hs.kokoro_ref())
        saved_wait = hs.KOKORO_TRY_WAIT
        self.addCleanup(setattr, hs, 'KOKORO_TRY_WAIT', saved_wait)
        hs.KOKORO_TRY_WAIT = 0
        with self.assertRaises(hs.Fail):
            hs.kokoro_try_again()
        hs.ai_state_set('kokoro', quickFails=1, lastReason='port 8880 is already used by another program')
        self.active.add('hearth-kokoro.service')
        hs.kokoro_clear_stop()
        # The restart itself clears the count; a quick failure right after is reported with its reason.
        saved_cmd = hs.cmd
        def restart_fails(args, timeout=60, cwd=None, env=None):
            r = saved_cmd(args, timeout, cwd, env)
            if args[:3] == ['systemctl', '--user', 'restart']:
                hs.ai_state_set('kokoro', quickFails=1, lastReason='port 8880 is already used by another program')
            return r
        hs.cmd = restart_fails
        with self.assertRaises(hs.Fail) as cm:
            hs.kokoro_try_again()
        self.assertIn('port 8880', str(cm.exception))
        hs.cmd = saved_cmd
        self.assertEqual(hs.kokoro_try_again()['note'], 'AI voices are running again ✓')

    def test_kokoro_exec_keeps_podmans_last_lines(self):
        import sys as _s
        saved = _s.stderr
        _s.stderr = open(os.devnull, 'w')
        self.addCleanup(setattr, _s, 'stderr', saved)
        self.addCleanup(_s.stderr.close)
        code, err = hs.kokoro_exec(['sh', '-c', 'echo one >&2; echo "Error: crun: executable file not found" >&2; exit 127'])
        self.assertEqual(code, 127)
        self.assertTrue(err.endswith('executable file not found'))
        self.assertEqual(hs.kokoro_exec(['/nonexistent/podman'])[0], 127)

    def test_kokoro_unit_cannot_loop_forever(self):
        u = (ROOT / 'os/system_files/usr/lib/systemd/user/hearth-kokoro.service').read_text()
        unit = u.split('[Service]')[0]
        self.assertIn('StartLimitBurst=', unit, 'systemd only honours start limits in [Unit]')
        self.assertIn('StartLimitIntervalSec=', unit)
        self.assertIn('Restart=on-failure', u)
        self.assertNotIn('Restart=always', u, 'given up = exit 0, so on-failure never starts it again')
        self.assertGreaterEqual(int(u.split('RestartSec=')[1].split()[0]), 10)

    # ---- ComfyUI: install, adopt, update, remove

    def test_install_clones_the_release_checks_its_commit_then_pytorch_cu128_and_requirements(self):
        r = hs.comfy_job()
        self.assertTrue(r['installed'])
        clone = self.c.ran('git', 'clone')[0]
        self.assertIn('--branch', clone)
        self.assertEqual(clone[clone.index('--branch') + 1], hs.COMFY_TAG)
        self.assertEqual(clone[-2], 'https://github.com/comfyanonymous/ComfyUI.git')
        pips = [c for c in self.c.calls if c[1:3] == ['-m', 'pip'] and 'install' in c]
        self.assertIn('https://download.pytorch.org/whl/cu128', pips[0])
        self.assertEqual(pips[0][-3:], ['torch', 'torchvision', 'torchaudio'])
        self.assertEqual((pips[1][-2:], 'install' in pips[1]), (['-r', 'requirements.txt'], True))
        st = hs.ai_state()['comfyui']
        self.assertEqual((st['installing'], st['cuda'], st['gpu']), (False, True, 'NVIDIA GeForce RTX 5070'))
        self.assertTrue(st['hearthMade'])
        self.assertTrue(os.path.isfile(os.path.join(self.cd, 'main.py')))
        self.assertFalse([c for c in self.c.calls if 'huggingface' in ' '.join(c) or 'civitai' in ' '.join(c)], 'never a model')
        self.assertFalse(os.listdir(os.path.join(self.cd, 'models', 'checkpoints')))

    def test_a_clone_that_isn_t_the_pinned_release_is_never_installed(self):
        self.c.commit = 'f' * 40
        with self.assertRaises(hs.Fail):
            hs.comfy_job()
        self.assertFalse(os.path.exists(self.cd))
        self.assertFalse(os.path.exists(self.cd + '.hearth-new'))
        self.assertIn('commit is different', hs.ai_state()['comfyui']['error'])
        self.assertFalse([c for c in self.c.calls if c[1:3] == ['-m', 'pip']], 'nothing installed after it')

    def test_your_own_comfyui_is_adopted_not_installed_twice_and_anything_else_is_left_alone(self):
        self.make_comfy(venv=False)
        hs.comfy_job()
        self.assertFalse(self.c.ran('git', 'clone'), 'adopted: no second copy')
        self.assertTrue(self.c.ran('/usr/bin/python3', '-m', 'venv'))
        self.assertTrue(os.path.exists(os.path.join(self.cd, 'models', 'checkpoints', 'illustrious.safetensors')))
        v = hs.home_ai_view()['pictures']
        self.assertTrue(v['existing'])
        self.assertEqual(v['modelFiles'], ['illustrious.safetensors'])
        # Torch already there (his script installed it): not downloaded again.
        self.c.torch = True
        self.c.calls.clear()
        hs.comfy_job()
        self.assertFalse([c for c in self.c.calls if '--index-url' in c])
        # Something else called ComfyUI, or a link: refused, untouched.
        other = tempfile.mkdtemp()
        hs.me = lambda: (USER, other)
        os.makedirs(os.path.join(other, 'ComfyUI'))
        open(os.path.join(other, 'ComfyUI', 'notes.txt'), 'w').write('mine')
        with self.assertRaises(hs.Fail):
            hs.comfy_job()
        self.assertEqual(os.listdir(os.path.join(other, 'ComfyUI')), ['notes.txt'])
        third = tempfile.mkdtemp()
        os.symlink(self.cd, os.path.join(third, 'ComfyUI'))
        hs.me = lambda: (USER, third)
        with self.assertRaises(hs.Fail):
            hs.comfy_job()

    def test_install_needs_git_venv_and_space_and_says_so(self):
        self.tools.discard('git')
        with self.assertRaises(hs.Fail):
            hs.comfy_job()
        self.assertIn('git', hs.ai_state()['comfyui']['error'])
        self.tools.add('git')
        hs.free_gb = lambda p: 4
        with self.assertRaises(hs.Fail):
            hs.comfy_job()
        self.assertIn('15 GB', hs.ai_state()['comfyui']['error'])

    def test_update_checks_the_tag_never_writes_over_your_changes_and_restarts_it(self):
        self.make_comfy()
        self.c.torch = True
        self.c.dirty = ' M nodes.py\n'
        with self.assertRaises(hs.Fail):
            hs.comfy_job(update=True)
        self.assertFalse(self.c.ran('git', '-C', self.cd, 'checkout'))
        self.c.dirty = ''
        self.active.add('hearth-comfyui.service')
        hs.comfy_job(update=True)
        fetch = self.c.ran('git', '-C', self.cd, 'fetch')[0]
        self.assertIn('refs/tags/%s:refs/tags/%s' % (hs.COMFY_TAG, hs.COMFY_TAG), fetch)
        self.assertTrue(self.c.ran('git', '-C', self.cd, 'checkout', '--detach', COMMIT))
        self.assertTrue(self.c.ran('systemctl', '--user', 'restart', 'hearth-comfyui.service'))
        # Already at or past the release: no checkout back to an older one.
        self.c.ancestor = True
        self.c.calls.clear()
        hs.comfy_job(update=True)
        self.assertFalse(self.c.ran('git', '-C', self.cd, 'checkout'))
        self.c.commit = 'e' * 40
        with self.assertRaises(hs.Fail):
            hs.comfy_job(update=True)

    def test_remove_keeps_your_models_pictures_and_workflows(self):
        self.make_comfy()
        r = hs.comfy_remove()
        self.assertEqual(sorted(r['kept']), ['input', 'models', 'output', 'user'])
        self.assertTrue(os.path.exists(os.path.join(self.cd, 'models', 'checkpoints', 'illustrious.safetensors')))
        self.assertTrue(os.path.exists(os.path.join(self.cd, 'output', 'ComfyUI_00001_.png')))
        for gone in ('venv', 'comfy', 'main.py', 'custom_nodes'):
            self.assertFalse(os.path.exists(os.path.join(self.cd, gone)), gone)
        self.assertTrue(self.c.ran('systemctl', '--user', 'disable', 'hearth-comfyui.timer'))

    def test_models_go_only_with_both_confirmations_and_a_link_is_never_followed(self):
        self.make_comfy()
        elsewhere = tempfile.mkdtemp()
        open(os.path.join(elsewhere, 'big.safetensors'), 'w').write('m')
        os.rename(os.path.join(self.cd, 'models'), os.path.join(self.cd, 'models-real'))
        os.symlink(elsewhere, os.path.join(self.cd, 'models'))
        self.assertEqual(hs.main(['x', 'pictures-remove', 'models', 'sure']), 1, 'one confirmation is not enough')
        self.assertTrue(os.path.islink(os.path.join(self.cd, 'models')))
        hs.comfy_remove(models=True)
        self.assertFalse(os.path.lexists(os.path.join(self.cd, 'models')))
        self.assertTrue(os.path.exists(os.path.join(elsewhere, 'big.safetensors')), 'the link goes, never what it points to')
        self.assertTrue(os.path.exists(os.path.join(self.cd, 'output', 'ComfyUI_00001_.png')))

    def test_remove_turns_its_switch_off_and_refuses_while_your_own_service_uses_it(self):
        self.make_comfy()
        hs.set_key('picturesOn', 'on')
        self.owner_unit(enabled=True)
        with self.assertRaises(hs.Fail):
            hs.comfy_remove()
        self.assertTrue(os.path.exists(os.path.join(self.cd, 'main.py')))
        self.c.owner_enabled = False
        self.active.discard('comfyui.service')
        r = hs.comfy_remove()
        self.assertEqual(r['turnedOff'], 'picturesOn')
        self.assertFalse(hs.load()['pictures']['on'])

    # ---- your own copies: taken over only when you say, given back as they were

    def test_your_own_comfyui_service_blocks_hearth_s_until_you_take_it_over_and_comes_back_after(self):
        self.make_comfy()
        self.owner_unit(enabled=True)
        with self.assertRaises(hs.Fail):
            hs.user_app_precheck('picturesOn', 'on')
        self.assertFalse(self.c.ran('systemctl', '--user', 'disable', '--now', 'comfyui.service'), 'looking never changes it')
        v = hs.home_ai_view()['pictures']
        self.assertEqual((v['owner']['there'], v['owner']['enabled']), (True, True))
        self.active.discard('comfyui.service')
        r = hs.comfy_takeover()
        self.assertTrue(self.c.ran('systemctl', '--user', 'disable', '--now', 'comfyui.service'))
        self.assertTrue(os.path.exists(os.path.join(hs.CONFIG_HOME, 'systemd', 'user', 'comfyui.service')), 'its file stays')
        self.assertTrue(hs.load()['pictures']['on'])
        self.assertEqual(r['applied']['app'], 'on')
        self.assertTrue(self.c.ran('systemctl', '--user', 'enable', 'hearth-comfyui.timer'))
        self.assertTrue(self.applied, 'root put its port behind the Tailscale-only rule')
        hs.comfy_giveback()
        self.assertFalse(hs.load()['pictures']['on'])
        self.assertTrue(self.c.ran('systemctl', '--user', 'stop', 'hearth-comfyui.service'))
        self.assertTrue(self.c.ran('systemctl', '--user', 'enable', '--now', 'comfyui.service'))

    def test_your_own_kokoro_container_is_stopped_only_when_you_take_it_over(self):
        self.c.kokoro_ps = 'kokoro running\n'
        with self.assertRaises(hs.Fail):
            hs.user_app_precheck('voicesOn', 'on')
        self.assertFalse(self.c.ran('podman', 'stop'))
        r = hs.kokoro_takeover()
        self.assertTrue(self.c.ran('podman', 'stop', 'kokoro'))
        self.assertFalse(self.c.ran('podman', 'rm'), 'never deleted')
        self.assertIn('Install', r['note'])
        hs.kokoro_giveback()
        self.assertTrue(self.c.ran('podman', 'start', 'kokoro'))

    # ---- Kokoro

    def test_kokoro_is_pulled_only_by_its_pinned_digest_and_removed_without_touching_yours(self):
        hs.kokoro_job()
        self.assertEqual(self.c.ran('podman', 'pull'), [['podman', 'pull', 'ghcr.io/remsky/kokoro-fastapi-cpu@' + DIGEST]])
        self.assertTrue(hs.kokoro_installed())
        self.assertEqual(hs.ai_state()['kokoro']['digest'], DIGEST)
        r = hs.kokoro_remove()
        self.assertEqual(self.c.ran('podman', 'rmi'), [['podman', 'rmi', 'ghcr.io/remsky/kokoro-fastapi-cpu@' + DIGEST]])
        self.assertFalse([c for c in self.c.calls if c[:2] == ['podman', 'rm'] or c[:2] == ['podman', 'stop'] and 'kokoro' in c],
                         'his own container is never touched')
        self.assertEqual(r['removed'], 'kokoro')
        hs.KOKORO_DIGEST = ''
        with self.assertRaises(hs.Fail):
            hs.kokoro_job()
        self.assertEqual(hs.main(['x', 'voices-install']), 1)

    def test_turning_one_on_starts_your_service_and_its_timer_and_off_deletes_nothing(self):
        hs.kokoro_job()
        self.assertEqual(hs.user_app_switch('kokoro', True), 'on')
        self.assertTrue(self.c.ran('systemctl', '--user', 'enable', 'hearth-kokoro.timer'))
        self.assertTrue(self.c.ran('systemctl', '--user', 'restart', 'hearth-kokoro.service'))
        self.assertEqual(hs.user_app_switch('kokoro', False), 'off')
        self.assertTrue(self.c.ran('systemctl', '--user', 'disable', 'hearth-kokoro.timer'))
        self.assertTrue(hs.kokoro_installed(), 'off keeps it installed')
        self.assertEqual(hs.user_app_switch('comfyui', True), 'not installed', 'never started without ComfyUI')

    def test_the_address_for_the_command_center_and_health(self):
        hs.kokoro_job()
        saved = hs.ts_name_ip
        self.addCleanup(setattr, hs, 'ts_name_ip', saved)
        hs.ts_name_ip = lambda: ('chris-hearth.tail1234.ts.net', '100.64.20.11')
        self.active.add('hearth-kokoro.service')
        hs.http_json = lambda m, u, b=None, timeout=5: {'status': 'healthy'} if u.endswith('/health') else {'voices': ['af_heart', 'am_adam']}
        v = hs.home_ai_view()['voices']
        self.assertEqual(v['url'], 'http://chris-hearth.tail1234.ts.net:8880')
        self.assertEqual(v['local'], 'http://localhost:8880')
        self.assertTrue(v['healthy'])
        self.assertEqual(v['voices'], 2)
        self.assertEqual(hs.home_ai_view()['pictures']['url'], 'http://chris-hearth.tail1234.ts.net:8188')

    # ---- Quick Access

    def test_quick_access_says_what_light_mode_holds_back(self):
        d = hs.load()
        self.assertEqual(hs.ai_app_quick(d, 'pictures', 'comfyui', True), {'on': False, 'state': 'off'})
        d['pictures'] = {'on': True, 'pause': True}
        self.assertEqual(hs.ai_app_quick(d, 'pictures', 'comfyui', False)['state'], 'ready')
        self.assertEqual(hs.ai_app_quick(d, 'pictures', 'comfyui', True)['state'], 'paused')
        d['voices'] = {'on': True, 'pause': False}
        self.assertEqual(hs.ai_app_quick(d, 'voices', 'kokoro', True)['state'], 'ready', 'voices keep talking while you play')


# ---------------------------------------------------------------------------------------------------- off by default, wiring

class OffByDefaultAI(unittest.TestCase):
    def test_their_user_units_are_started_only_by_their_timers_and_never_hold_up_starting(self):
        for n in ('hearth-comfyui', 'hearth-kokoro'):
            svc = (UNITS / 'user' / (n + '.service')).read_text()
            timer = (UNITS / 'user' / (n + '.timer')).read_text()
            self.assertNotIn('[Install]', svc, n)
            self.assertIn('WantedBy=timers.target', timer)
            self.assertIn('hearth-home-server ai-run', svc)
            if n == 'hearth-kokoro':
                unit, _, service = svc.partition('[Service]')
                self.assertIn('StartLimitIntervalSec=300', unit)
                self.assertIn('StartLimitBurst=5', unit)
                self.assertNotIn('StartLimitIntervalSec', service)
            for text in (svc, timer):
                self.assertNotIn('Requires=', text)
                self.assertNotIn('network-online', text)
                for t in ('default.target', 'graphical-session.target', 'nimbus', 'gamescope', 'steam'):
                    self.assertNotIn('WantedBy=' + t, text)
        self.assertIn('ConditionPathExists=%h/ComfyUI/venv/bin/python', (UNITS / 'user' / 'hearth-comfyui.service').read_text())
        for wants in UNITS.glob('**/*.wants'):
            for n in os.listdir(wants):
                self.assertFalse(n.startswith(('hearth-comfyui', 'hearth-kokoro')), n)

    def test_the_image_bakes_nothing_in_and_checks_they_are_off(self):
        b = (ROOT / 'os-bases' / 'peppermint' / 'build.sh').read_text()
        block = b.split('# ---- Hearth home server')[1].split('# ---- end of Hearth home server')[0]
        self.assertIn('hearth-comfyui.timer hearth-kokoro.timer', block.split('systemctl --global disable')[1].split('\n')[0])
        self.assertIn('ComfyUI or Kokoro is in the image', block)
        for bad in ('git clone', 'pip install', 'podman pull', 'download.pytorch.org', 'kokoro-fastapi', 'systemctl enable'):
            self.assertNotIn(bad, block)
        y = (ROOT / '.github' / 'workflows' / 'base-peppermint.yml').read_text()
        self.assertIn('AI pictures and AI voices are user services that are off', y)
        self.assertIn("ComfyUI and the Kokoro image aren't in the image", y)
        self.assertIn('test_hearth_home_ai.py', (ROOT / '.github' / 'workflows' / 'home-server.yml').read_text())

    def test_the_pages_offer_everything_and_keep_it_visible(self):
        svc = (SHELL / 'SetHomeServices.qml').read_text()
        for want in ('"pictures-install"', '"pictures-update"', '"pictures-takeover"', '"pictures-giveback"', '"picturesOn"', '"picturesPause"',
                     '"pictures-remove", "models", "sure", "really-sure"', '"voices-install"', '"voices-remove"', '"voicesOn"', '"voicesPause"',
                     '"voices-takeover"', 'fixSvc("kokoro"', 'AI voices are on, but failing to start',
                     'Models folder', 'Paste this into the Command Center', 'Speech servers › Kokoro-FastAPI', 'wl-copy'):
            self.assertIn(want, svc)
        # Always shown, in the redesign's "AI on this PC" group: no hide-until-seen on Services.
        self.assertIn('SetHeader { text: "AI on this PC" }', svc)
        self.assertIn('// AI pictures and AI voices are always shown here.', svc)
        for row in ('"Install AI pictures (ComfyUI)"', 'title: "Install AI voices (Kokoro)"'):
            self.assertIn(row, svc)
        ai = (SHELL / 'SetHomeAI.qml').read_text()
        self.assertIn('SetHeader { text: "Pictures and voices" }', ai, 'next to the chat models, always shown')
        self.assertIn('"Pictures"', (SHELL / 'SetHomeServer.qml').read_text(), 'the Overview counts them')
        self.assertIn('aiAppsLine', (ROOT / 'hosts' / 'decky-hearth-link' / 'src' / 'index.tsx').read_text(), 'Quick Access says it')

    def test_no_shell_and_no_listening_everywhere(self):
        src = (SHELL / 'hearth-home-server').read_text()
        block = src.split('# ------------------------------------------------------------------ AI pictures (ComfyUI)')[1].split('# ------------------------------------------------------------------ files & links')[0]
        self.assertNotIn('shell=True', block)
        self.assertNotIn('0.0.0.0', block)
        self.assertNotIn("'::'", block)
        self.assertRegex(hs.COMFY_COMMIT, r'^[0-9a-f]{40}$')
        self.assertTrue(hs.TORCH_INDEX.startswith('https://download.pytorch.org/'))
        self.assertTrue(hs.KOKORO_DIGEST == '' or hs.SHA256_DIGEST_RE.fullmatch(hs.KOKORO_DIGEST))


if __name__ == '__main__':
    unittest.main()
