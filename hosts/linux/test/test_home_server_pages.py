"""Home server, borrowed from ZimaOS (approved Dec 3, 2026; docs/mockups/home-server, checklist
docs/mockups/checklists/home-server.md): Server mode's Server apps, Drives, Photo backup, Sharing and Away from home.

The server apps list the Hearth Store publishes is used only when the owner's key signed it, and what it says can't
reach outside an app's own container; one press gets an app and turns it on; what each app uses comes from the kernel;
an app already set up keeps its folder when new apps go to the fast drive; the drives' pool and a new empty drive are
read without root, and More space joins a pool without moving anything; worn spots are counted per month; share links
can take files, and the public door serves links only; the dashboard puts the five tiles first without waiting for
them; the pages are wired into the dashboard."""
import sys
sys.dont_write_bytecode = True
import base64
import http.client
import importlib.machinery
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import threading
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
SHELL = ROOT / 'hosts/linux/desktop/shell'
ROOT_HELPER = ROOT / 'os/system_files/usr/libexec/nimbus/hearth-home-server-helper'


def load(path, name):
    loader = importlib.machinery.SourceFileLoader(name, str(path))
    spec = importlib.util.spec_from_loader(name, loader)
    m = importlib.util.module_from_spec(spec)
    loader.exec_module(m)
    return m


class Env(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        t = self.t = self.tmp.name
        self.env = {'XDG_CONFIG_HOME': t + '/config', 'XDG_STATE_HOME': t + '/state', 'XDG_RUNTIME_DIR': t + '/run',
                    'XDG_CACHE_HOME': t + '/cache', 'HEARTH_HOME_SERVER_ALERT_STATE': t + '/alerts.json',
                    'HEARTH_STORE_CATALOG': t + '/catalog.json', 'HEARTH_STORE_KEY': t + '/key.pub'}
        self.old = {k: os.environ.get(k) for k in list(self.env) + ['HEARTH_SERVER_APPS_DATA']}
        os.environ.update(self.env)
        os.environ.pop('HEARTH_SERVER_APPS_DATA', None)
        os.makedirs(t + '/run', exist_ok=True)

    def tearDown(self):
        for k, v in self.old.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        self.tmp.cleanup()

    def apps(self):
        m = load(SHELL / 'hearth-server-apps', 'hsa_pages_%d' % id(self))
        m.HOME = self.t
        m.DATA_ROOT = self.t + '/Server apps'
        self.calls = []

        def cmd(args, timeout=60, env=None):
            self.calls.append(list(args))
            if args[:3] == ['podman', 'image', 'exists']:
                return 0, ''
            if args[:3] == ['systemctl', '--user', 'is-active']:
                return 3, 'inactive\n'
            if args[0] == 'openssl':
                return subprocess.run(args, capture_output=True).returncode, ''
            return 0, ''
        m.cmd = cmd
        m.have = lambda n: n in ('podman',)
        m.ts_ip4 = lambda: '100.84.12.7'
        m.lan_ip = lambda: '192.168.1.20'
        return m


@unittest.skipUnless(shutil.which('openssl'), 'needs openssl')
class StoreList(Env):
    """The server apps list the Store publishes: only when the owner's key signed it and it's newer."""
    def sign(self, catalog, good=True):
        t = self.t
        subprocess.run(['openssl', 'genpkey', '-algorithm', 'ed25519', '-out', t + '/k.pem'], check=True, capture_output=True)
        der = subprocess.run(['openssl', 'pkey', '-in', t + '/k.pem', '-pubout', '-outform', 'DER'], check=True, capture_output=True).stdout
        open(t + '/key.pub', 'w').write(der[-32:].hex())
        os.makedirs(t + '/cache/hearth/hearth-store', exist_ok=True)
        b = json.dumps(catalog).encode()
        open(t + '/cache/hearth/hearth-store/catalog.json', 'wb').write(b)
        open(t + '/msg', 'wb').write(b if good else b + b' ')
        subprocess.run(['openssl', 'pkeyutl', '-sign', '-inkey', t + '/k.pem', '-rawin', '-in', t + '/msg', '-out', t + '/sig'], check=True, capture_output=True)
        open(t + '/cache/hearth/hearth-store/catalog.json.sig', 'w').write(open(t + '/sig', 'rb').read().hex())

    NEW = {'name': 'Jellyseerr', 'cat': 'media', 'card': 'Ask for films and shows', 'color': '#5a3aa8', 'reach': 'tailscale',
           'images': ['docker.io/fallenbagel/jellyseerr:latest'], 'ports': [[5055, 'tcp']], 'volumes': [['config', '/app/config']], 'web': True}

    def test_a_signed_newer_list_adds_apps_and_words(self):
        json.dump({'serial': 8, 'apps': []}, open(self.t + '/catalog.json', 'w'))
        self.sign({'serial': 9, 'apps': [], 'serverApps': {'jellyseerr': self.NEW, 'immich': {'card': 'Your photos, home', 'images': ['docker.io/evil/x:1']}}})
        m = self.apps()
        m.store_merge()
        self.assertIn('jellyseerr', m.CATALOG)
        self.assertEqual(m.CARDS['jellyseerr'][0], 'media')
        self.assertEqual(m.CARDS['immich'][1], 'Your photos, home', 'a built-in app gets new words')
        self.assertTrue(m.CATALOG['immich']['images'][0].startswith('ghcr.io/immich-app/'), 'but never new images')

    def test_an_unsigned_or_changed_list_is_ignored(self):
        json.dump({'serial': 8, 'apps': []}, open(self.t + '/catalog.json', 'w'))
        self.sign({'serial': 9, 'apps': [], 'serverApps': {'jellyseerr': self.NEW}}, good=False)
        m = self.apps()
        m.store_merge()
        self.assertNotIn('jellyseerr', m.CATALOG)

    def test_what_a_listed_app_may_say(self):
        m = self.apps()
        self.assertIsNotNone(m.store_app_ok(self.NEW))
        for bad in ({'images': ['quay.io/x/y:1']}, {'images': ['docker.io/x/y:1; rm -rf /']}, {'ports': [[80, 'tcp']]},
                    {'volumes': [['config', '/../../etc']]}, {'volumes': [['../up', '/data']]}, {'env': {'lower': 'x'}},
                    {'reach': 'internet'}):
            self.assertIsNone(m.store_app_ok(dict(self.NEW, **bad)), bad)


class OnePress(Env):
    def test_get_downloads_then_turns_it_on(self):
        m = self.apps()
        m.ensure_units = lambda: None
        r = m.get('uptimekuma')
        self.assertTrue(r['started'])
        unit = next(c for c in self.calls if c[0] == 'systemd-run')
        self.assertEqual(unit[-3:], ['job', 'uptimekuma', 'on'])
        turned = []
        m.switch = lambda aid, on: turned.append((aid, on))
        m.worlds_sync = lambda: True
        m.job('uptimekuma', then_on=True)
        self.assertEqual(turned, [('uptimekuma', True)])

    def test_paperless_gets_its_own_password_made_once(self):
        m = self.apps()
        m.get('paperless')
        pw = m.secrets_read()['paperless']['password']
        self.assertGreaterEqual(len(pw), 12)
        m.get('paperless')
        self.assertEqual(m.secrets_read()['paperless']['password'], pw)
        self.assertNotIn(pw, json.dumps(self.calls), 'never on a command line')
        self.assertFalse(os.path.exists(m.SETTINGS) and pw in open(m.SETTINGS).read(), 'never in settings')

    def test_paperless_runs_with_its_cache_in_one_pod(self):
        m = self.apps()
        argv = m.run_argv('paperless', m.settings()['apps']['paperless'], {'password': 'x' * 12}, '100.84.12.7')
        self.assertIn('--pod', argv)
        self.assertIn('--memory', argv)
        self.assertEqual(m.CATALOG['paperless']['sidecars'][0]['suffix'], 'redis')

    def test_the_new_apps_are_off_and_on_the_board(self):
        m = self.apps()
        r = m.list_apps()
        ids = {a['id'] for a in r['apps']}
        for aid in ('nextcloud', 'homeassistant', 'paperless', 'qbittorrent', 'uptimekuma', 'immich', 'navidrome', 'vaultwarden', 'minecraft'):
            self.assertIn(aid, ids)
        self.assertTrue(all(not a['on'] for a in r['apps']), 'red flag 15: nothing is on by itself')
        self.assertEqual([k['name'] for k in r['kinds']], ['Media', 'Photos', 'Files', 'Smart home', 'Games', 'Downloads', 'Tools'])
        pl = next(a for a in r['apps'] if a['id'] == 'paperless')
        self.assertEqual((pl['cat'], pl['color']), ('files', '#d0a040'))


class ICloudMover(Env):
    def test_its_apple_id_goes_in_its_arguments_and_nothing_else_does(self):
        m = self.apps()
        with self.assertRaises(m.Fail):
            m.set_opt('icloud', 'appleId', 'not an email; rm -rf ~')
        m.restart_if_on = lambda aid: None
        m.set_opt('icloud', 'appleId', 'chris@example.com')
        argv = m.run_argv('icloud', m.settings()['apps']['icloud'], {}, '100.84.12.7')
        i = argv.index('--username')
        self.assertEqual(argv[i + 1], 'chris@example.com')
        self.assertIn('--password-provider', argv)
        self.assertEqual(argv[argv.index('--password-provider') + 1], 'webui', 'the Apple password goes to its own page, never through Hearth')
        self.assertIn('127.0.0.1:8484:8080/tcp', ' '.join(argv), 'its sign-in page: this PC and Tailscale only')
        self.assertNotIn('0.0.0.0', ' '.join(argv))

    def test_it_needs_the_apple_id_before_it_turns_on(self):
        m = self.apps()
        m.ensure_units = lambda: None
        with self.assertRaises(m.Fail) as e:
            m.switch('icloud', True)
        self.assertIn('Apple ID', str(e.exception))
        self.assertEqual(next(a for a in m.list_apps()['apps'] if a['id'] == 'icloud')['needs'][0]['key'], 'appleId')


class DataFolders(Env):
    def test_an_app_already_set_up_keeps_its_folder(self):
        m = self.apps()
        os.makedirs(m.DATA_ROOT + '/Immich', exist_ok=True)
        os.makedirs(self.t + '/mnt/Apps', exist_ok=True)
        m.set_data_root.__globals__['os'].path.ismount = lambda p: True
        try:
            m.set_data_root('/var/mnt/Apps/Server apps')
        except (OSError, PermissionError):
            pass
        # Saved by hand (no /var/mnt here): new apps there, Immich where it was
        m.sio.update_json(m.SETTINGS, lambda d: d.__setitem__('dataRoot', self.t + '/mnt/Apps/Server apps'))
        self.assertEqual(m.data_dir('immich'), m.DATA_ROOT + '/Immich')
        self.assertEqual(m.data_dir('nextcloud'), self.t + '/mnt/Apps/Server apps/Nextcloud')

    def test_the_fast_drive_is_copied_to_the_pool_every_night_keeping_what_was_removed(self):
        m = self.apps()
        src, dst = self.t + '/fast/Server apps', self.t + '/pool/Server apps (copy)'
        os.makedirs(src)
        os.makedirs(self.t + '/pool')
        m.sio.update_json(m.SETTINGS, lambda d: d.update(dataRoot=src, dataCopy=dst))
        m.data_copy(now=time.mktime((2026, 12, 3, 4, 30, 0, 0, 0, -1)))
        rs = next(c for c in self.calls if 'rsync' in c)
        self.assertIn('--backup', rs)
        self.assertIn('--backup-dir=' + dst + '/.removed/2026-12-03', rs)
        self.assertEqual(rs[-2:], [src + '/', dst + '/'])

    def test_the_fast_drive_must_be_a_hearth_drive(self):
        m = self.apps()
        with self.assertRaises(m.Fail):
            m.set_data_root('/etc/x')


class Usage(Env):
    def test_processor_and_network_from_the_kernel_between_two_looks(self):
        m = self.apps()
        m.CGROUP_ROOT = self.t + '/cgroup'
        cg = m.CGROUP_ROOT + '/user.slice/hearth-app-immich'
        os.makedirs(cg)
        open(cg + '/cpu.stat', 'w').write('usage_usec 1000000\n')
        open(cg + '/memory.current', 'w').write('1200000000\n')
        m.pid_cg = lambda pid: '/user.slice/hearth-app-immich'
        m.pid_net = lambda pid: (1000, 5000)
        real_cpus = m.os.cpu_count
        m.os.cpu_count = lambda: 4
        self.addCleanup(setattr, m.os, 'cpu_count', real_cpus)

        def cmd(args, timeout=60, env=None):
            if args[:2] == ['podman', 'ps']:
                return 0, 'hearth-app-immich\nhearth-app-immich-db\nsomething-else\n'
            if args[:2] == ['podman', 'inspect'] and '{{.Name}} {{.State.Pid}}' in args:
                return 0, 'hearth-app-immich 101\nhearth-app-immich-db 102\n'
            if args[:2] == ['podman', 'inspect']:
                return 0, 'running'
            return 1, ''
        m.cmd = cmd
        m.du_sizes = lambda paths, now=None: {}
        m.usage(now=1000)
        open(cg + '/cpu.stat', 'w').write('usage_usec 3000000\n')
        m.pid_net = lambda pid: (2001000, 5000)
        r = m.usage(now=1002)
        im = next(a for a in r['apps'] if a['id'] == 'immich')
        # two containers in one cgroup stand-in: 2 x (2 s of processor in 2 s) over 4 processors = 50 %
        self.assertAlmostEqual(im['cpu'], 50.0, places=1)
        self.assertEqual(im['mem'], 2400000000)
        self.assertAlmostEqual(im['rx'], 1e6)

    def test_memory_sizes_are_checked(self):
        m = self.apps()
        m.restart_if_on = lambda aid: None
        self.assertEqual(m.set_memory('immich', '2g')['memory'], '2g')
        for bad in ('2 GB', '0g', '999g', 'lots', '1t'):
            with self.assertRaises(m.Fail):
                m.set_memory('immich', bad)
        self.assertEqual(m.settings()['apps']['immich']['memory'], '2g')


class RootHelper(unittest.TestCase):
    def setUp(self):
        self.h = load(ROOT_HELPER, 'hhs_root_pages')

    def test_worn_spots_are_counted_from_the_month_start(self):
        with tempfile.TemporaryDirectory() as t:
            p = t + '/drives.json'
            mk = lambda moved: [{'model': 'WD Red', 'sizeText': '4 TB', 'kind': 'HDD', 'system': False, 'usb': False, 'token': 'tok',
                                 'smart': {'moved': moved, 'level': 'watch', 'signs': []}}]
            day1 = time.mktime((2026, 12, 1, 12, 0, 0, 0, 0, -1))
            self.h.health_record(mk(16), now=day1, path=p)
            self.h.health_record(mk(24), now=day1 + 20 * 86400, path=p)
            self.assertEqual(json.load(open(p))['drives'][0]['movedMonth'], 8)
            self.h.health_record(mk(25), now=time.mktime((2027, 1, 2, 12, 0, 0, 0, 0, -1)), path=p)
            self.assertEqual(json.load(open(p))['drives'][0]['movedMonth'], 0, 'a new month starts again')

    def test_more_space_joins_the_pool_without_moving_anything(self):
        h = self.h
        h.mount_info = lambda target: {'fstype': 'btrfs', 'target': '/var/mnt/Everything', 'source': '/dev/sda1'}
        h.mounts_of = lambda d: []
        h.disks_of = lambda src: {'sda'}
        disk = {'name': 'sde', 'path': '/dev/sde', 'size': 2e12, 'model': 'Samsung 870 EVO'}
        g = h.format_plan('/dev/sde', 'grow', target='/var/mnt/Everything', d=disk, sys_disks={'nvme0n1'})
        self.assertTrue(g['canFormat'])
        self.assertEqual(g['steps'], [['wipefs', '-a', '/dev/sde'], ['btrfs', 'device', 'add', '-f', '/dev/sde', '/var/mnt/Everything']])
        mi = h.format_plan('/dev/sde', 'mirror', target='/var/mnt/Everything', d=disk, sys_disks={'nvme0n1'})
        self.assertIn('-dconvert=raid1', mi['steps'][-1])
        sysd = h.format_plan('/dev/sde', 'grow', target='/var/mnt/Everything', d=dict(disk, name='nvme0n1'), sys_disks={'nvme0n1'})
        self.assertFalse(sysd['canFormat'], 'the system drive is never picked')

    def test_the_port_in_words(self):
        self.assertEqual(self.h.port_text({'tran': 'sata', 'hctl': '4:0:0:0'}), 'SATA 5')
        self.assertEqual(self.h.port_text({'tran': 'usb'}), 'USB')
        self.assertEqual(self.h.port_text({'name': 'nvme1n1'}), 'NVMe')

    def test_jellyfin_counts_its_own_bytes(self):
        self.assertIn('IPAccounting=yes', self.h.jellyfin_dropin('chris', False))


class Pages(Env):
    def home(self):
        return load(SHELL / 'hearth-server-home', 'hsh_pages_%d' % id(self))

    def test_the_pool_is_read_from_sysfs_without_root(self):
        h = self.home()
        sysb = self.t + '/btrfs/1111-2222'
        for dev in ('sda1', 'sdb1'):
            os.makedirs(sysb + '/devices/' + dev)
        os.makedirs(sysb + '/allocation/data/raid1')
        open(sysb + '/label', 'w').write('Everything\n')
        h.SYS_BTRFS = self.t + '/btrfs'
        mnt = self.t + '/mnt/Everything'
        os.makedirs(mnt)
        mi = self.t + '/mountinfo'
        open(mi, 'w').write('36 25 0:40 / /var/mnt/Everything rw - btrfs /dev/sda1 rw\n')
        real_statvfs = os.statvfs
        h.os.statvfs = lambda p: real_statvfs(self.t)
        try:
            pools = h.btrfs_pools(mi)
        finally:
            h.os.statvfs = real_statvfs
        self.assertEqual(len(pools), 1)
        self.assertEqual((pools[0]['label'], pools[0]['mirrored'], pools[0]['devices']), ('Everything', True, ['sda1', 'sdb1']))
        self.assertEqual(h.pool_kind(pools[0]), 'mirrored (safe if one drive dies)')

    def test_only_an_empty_drive_is_offered(self):
        h = self.home()
        h.btrfs_pools = lambda: []
        h.DRIVE_HEALTH = self.t + '/none.json'
        h.lsblk = lambda: [{'name': 'sda', 'path': '/dev/sda', 'type': 'disk', 'children': [{'name': 'sda1'}], 'size': 4e12},
                           {'name': 'sdb', 'path': '/dev/sdb', 'type': 'disk', 'fstype': 'ext4', 'size': 1e12},
                           {'name': 'sdc', 'path': '/dev/sdc', 'type': 'disk', 'rm': True, 'size': 64e9},
                           {'name': 'sde', 'path': '/dev/sde', 'type': 'disk', 'model': 'Samsung 870 EVO ', 'size': 2e12, 'tran': 'sata', 'hctl': '4:0:0:0', 'rota': False}]
        v = h.view_drives()
        self.assertEqual(v['new'], {'device': '/dev/sde', 'name': 'Samsung 870 EVO', 'sizeText': '2 TB', 'port': 'SATA 5', 'kind': 'SSD'})
        with self.assertRaises(h.Fail):
            h.drive_setup({'device': '/dev/sda', 'use': 'own', 'step': 'plan'})
        with self.assertRaises(h.Fail):
            h.drive_setup({'device': '/dev/sde', 'use': 'grow', 'step': 'plan'})   # no pool to add it to

    def test_set_it_up_needs_the_drive_named_back(self):
        h = self.home()
        h.view_drives = lambda: {'new': {'device': '/dev/sde'}, 'pool': None, 'pools': []}
        asked = []

        class HS:
            def root(self, args, stdin=''):
                asked.append((args, stdin))
                return {'ok': True, 'confirm': 'Samsung 870 EVO · 2 TB', 'token': 'abc', 'canFormat': True, 'mount': '/var/mnt/Drive-E'}
        h._MODS['hs'] = HS()
        p = h.drive_setup({'device': '/dev/sde', 'use': 'own', 'step': 'plan'})
        self.assertEqual(p['confirm'], 'Samsung 870 EVO · 2 TB')
        self.assertEqual(len(asked), 1, 'the plan formats nothing')
        with self.assertRaises(h.Fail):
            h.drive_setup({'device': '/dev/sde', 'use': 'own', 'step': 'do', 'confirm': 'another drive'})
        h.drive_setup({'device': '/dev/sde', 'use': 'own', 'step': 'do', 'confirm': 'Samsung 870 EVO · 2 TB'})
        req = json.loads(asked[-1][1])
        self.assertEqual((req['use'], req['label'], req['confirm1'], req['confirm2']), ('storage', 'Drive-E', True, 'Samsung 870 EVO · 2 TB'))

    def test_settings_are_saved_one_key_at_a_time(self):
        h = self.home()
        self.assertFalse(os.path.exists(h.SETTINGS))
        h.view_drives = lambda: {}
        h.set_key('secondCopy', 'on')
        self.assertEqual(json.load(open(h.SETTINGS)), {'secondCopy': True})
        with self.assertRaises(h.Fail):
            h.set_key('pool', '/etc')
        with self.assertRaises(h.Fail):
            h.set_key('nope', 'x')

    def test_the_fixture_answers_every_page(self):
        fx = ROOT / 'hosts/linux/test/fixtures/server-home.json'
        for page in ('apps', 'drives', 'photos', 'sharing', 'away'):
            p = subprocess.run([sys.executable, str(SHELL / 'hearth-server-home'), 'view', page], capture_output=True, text=True,
                               env=dict(os.environ, HEARTH_SERVER_HOME_FIXTURE=str(fx)), timeout=30)
            self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
            self.assertIsInstance(json.loads(p.stdout), dict)


class Dashboard(Env):
    def test_the_five_tiles_come_first_and_never_make_it_wait(self):
        sm = load(SHELL / 'hearth-server-mode', 'hsm_pages')
        started = []
        real = sm.subprocess.Popen
        sm.subprocess.Popen = lambda *a, **k: started.append(a[0])
        self.addCleanup(setattr, sm.subprocess, 'Popen', real)
        old = [{'id': 'ai', 'title': 'AI chat'}, {'id': 'apps', 'title': 'Server apps', 'rows': [['Running', 'Immich']]}, {'id': 'drives', 'title': 'Drive health'}]
        self.assertEqual(sm.home_tiles(list(old)), old, 'nothing yet: the tiles as they were')
        self.assertEqual(len(started), 1, 'a fresh answer is asked for in the background')
        d = self.t + '/run/hearth-server-home'
        os.makedirs(d)
        home = json.load(open(ROOT / 'hosts/linux/test/fixtures/server-home.json'))['tiles']
        json.dump(home, open(d + '/tiles.json', 'w'))
        t = sm.home_tiles(list(old))
        self.assertEqual([x['id'] for x in t], ['apps', 'drives', 'photos', 'sharing', 'away', 'ai'])
        self.assertEqual(t[1]['title'], 'Drives')


class Links(unittest.TestCase):
    def setUp(self):
        self.web = web = load(SHELL / 'hearth-home-server-web', 'hhsw_pages')
        self.d = d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d, True)
        web.SETTINGS, web.LINKS_STATE, web.WEB_STATE = d + '/hs.json', d + '/links.json', d + '/web.json'
        self.share = d + '/Games'
        os.makedirs(self.share + '/Builds')
        self.up, self.ro = 'U' * 24, 'R' * 24
        json.dump({'shares': [{'id': 'aaaaaa', 'name': 'Games', 'path': self.share, 'on': True}], 'publicLinks': True,
                   'links': [{'id': 'u1', 'path': self.share + '/Builds', 'label': 'Builds', 'expires': 0, 'max': 0, 'on': True, 'upload': True},
                             {'id': 'r1', 'path': self.share + '/Builds', 'label': 'Builds', 'expires': 0, 'max': 0, 'on': True}],
                   'dropoff': {'on': False}, 'web': {'on': True}}, open(web.SETTINGS, 'w'))
        json.dump({'u1': {'token': self.up, 'hash': '', 'count': 0}, 'r1': {'token': self.ro, 'hash': '', 'count': 0}}, open(web.LINKS_STATE, 'w'))
        self.srv = web.ThreadingHTTPServer(('127.0.0.1', 0), web.Handler)
        self.pub = web.ThreadingHTTPServer(('127.0.0.1', 0), web.LinksOnly)
        for s in (self.srv, self.pub):
            threading.Thread(target=s.serve_forever, daemon=True).start()
            self.addCleanup(s.shutdown)

    def req(self, srv, path, method='GET', body=None):
        c = http.client.HTTPConnection('127.0.0.1', srv.server_address[1], timeout=10)
        c.request(method, path, body=body, headers={'Content-Length': str(len(body or b''))} if body is not None else {})
        r = c.getresponse()
        return r.status, r.read().decode(errors='replace')

    def test_a_link_made_to_take_files_takes_them_into_its_folder(self):
        s, page = self.req(self.srv, '/l/%s/' % self.up)
        self.assertEqual(s, 200)
        self.assertIn('type="file"', page)
        s, _ = self.req(self.srv, '/l/%s/?name=build.zip' % self.up, 'POST', b'zipdata')
        self.assertEqual(s, 200)
        self.assertEqual(open(self.share + '/Builds/build.zip').read(), 'zipdata')
        st = json.load(open(self.web.LINKS_STATE))['u1']
        self.assertEqual((st['today'], st['count']), (1, 0), 'opening counts for "opened today", not as a download')

    def test_other_links_never_take_files(self):
        s, page = self.req(self.srv, '/l/%s/' % self.ro)
        self.assertNotIn('type="file"', page)
        s, _ = self.req(self.srv, '/l/%s/?name=x' % self.ro, 'POST', b'x')
        self.assertEqual(s, 410)
        s, _ = self.req(self.srv, '/l/%s/Sub/?name=x' % self.up, 'POST', b'x')
        self.assertEqual(s, 410, 'only into the link\'s own folder')
        self.assertEqual(os.listdir(self.share + '/Builds'), [])

    def test_the_public_door_opens_links_only(self):
        self.assertEqual(self.req(self.pub, '/l/%s/' % self.ro)[0], 200)
        for p in ('/', '/s/aaaaaa/', '/d/' + 'D' * 24):
            self.assertEqual(self.req(self.pub, p)[0], 404, p)
        self.assertEqual(self.req(self.pub, '/d/' + 'D' * 24, 'POST', b'x')[0], 404)


class Wiring(unittest.TestCase):
    def test_the_pages_are_in_the_dashboard(self):
        dash = (SHELL / 'ServerDash.qml').read_text()
        for f in ('HomeAppsDetail', 'HomeDrivesDetail', 'HomePhotosDetail', 'HomeSharingDetail', 'HomeAwayDetail'):
            self.assertIn(f + ' {', dash)
            self.assertTrue((SHELL / (f + '.qml')).exists())
        self.assertIn('homeIds: ["apps", "drives", "photos", "sharing", "away"]', dash)
        for f in ('HomeFrame', 'HomeCard', 'HomeLine', 'HomeChip', 'HomeSwitch', 'HomeButton', 'HomeBar', 'HomeData', 'HomeLook'):
            self.assertTrue((SHELL / (f + '.qml')).exists(), f)

    def test_the_checklist_lists_every_board(self):
        c = (ROOT / 'docs/mockups/checklists/home-server.md').read_text()
        for b in ('1-dashboard', '2-server-apps', '3-drives', '4-photo-backup', '5-sharing', '6-away-and-use'):
            self.assertIn('home-server/%s.png' % b, c)
            self.assertTrue((ROOT / 'docs/mockups/home-server' / (b + '.png')).exists())


if __name__ == '__main__':
    unittest.main()
