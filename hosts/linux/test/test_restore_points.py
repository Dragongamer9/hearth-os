"""Restore points (hearth-storage-helper restore-points, Dec 12, 2026): the owner's Legion Go had ~440 GB held by
hourly snapshots of /var/home that Storage never showed, so deleting files freed nothing. These check what they hold
is worked out right (sharing between points counted once), the auto-drop's order (oldest first, kept and newest never),
its threshold math, that the settings never change by themselves, and that Storage's summary counts the snapshots."""
import importlib.machinery
import importlib.util
import json
import os
import re
import shutil
import tempfile
import unittest
from unittest import mock

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
PATH = os.path.join(ROOT, 'os/system_files/usr/libexec/nimbus/hearth-storage-helper')
loader = importlib.machinery.SourceFileLoader('hsh_rp', PATH)
spec = importlib.util.spec_from_loader('hsh_rp', loader)
h = importlib.util.module_from_spec(spec)
loader.exec_module(h)
GB = 1000 ** 3


def names(n, day=1):
    """n hourly point names, oldest first."""
    return ['2026-12-%02d_%02d00' % (day + i // 24, i % 24) for i in range(n)]


def pts(ns, kept=()):
    return h.with_kinds([{'name': n, 'kept': n in kept, 'at': 0} for n in ns])


class Held(unittest.TestCase):
    def test_a_deleted_game_held_by_every_point_counts_once(self):
        # The owner's case: a 400 GB game in all 30 points, deleted from home: each point alone frees nothing, all of
        # them together free 400 GB (what each point's own "exclusive" size could never show).
        ns = names(30)
        live = {1: 100, 2: 200}
        snaps = [(n, [(1, 100, 5 * GB, 'a'), (3, 300, 400 * GB, 'game')]) for n in ns]
        r = h.held(live, snaps)
        self.assertEqual(r['total'], 400 * GB)
        self.assertTrue(all(r['points'][n]['alone'] == 0 for n in ns))
        self.assertEqual(r['points'][ns[-1]]['upto'], 400 * GB)
        self.assertEqual(r['points'][ns[-2]]['upto'], 0)

    def test_versions_alone_and_upto(self):
        live = {1: 3}
        snaps = [('p0', [(1, 1, 10, 'f'), (2, 1, 7, 'g')]),     # f's first version, g (deleted since)
                 ('p1', [(1, 2, 10, 'f'), (2, 1, 7, 'g')]),     # f's second version, g
                 ('p2', [(1, 3, 10, 'f')])]                     # f as it is now: nothing held
        r = h.held(live, snaps, diff=lambda i, rel, ino, size: size // 2)
        # f changed in place: only its changed half is held (diff); g is held by p0 and p1 together.
        self.assertEqual(r['total'], 5 + 5 + 7)
        self.assertEqual(r['points']['p0'], {'alone': 5, 'upto': 5})
        self.assertEqual(r['points']['p1'], {'alone': 5, 'upto': 17})
        self.assertEqual(r['points']['p2'], {'alone': 0, 'upto': 17})

    def test_walk_reads_files_and_skips(self):
        d = tempfile.mkdtemp()
        try:
            os.makedirs(os.path.join(d, 'me', 'sub'))
            os.makedirs(os.path.join(d, h.SNAPDIR, 'x'))
            open(os.path.join(d, 'me', 'sub', 'f'), 'w').write('hello' * 1000)
            open(os.path.join(d, h.SNAPDIR, 'x', 'g'), 'w').write('x')
            got = list(h.walk(d, skip=(h.SNAPDIR,)))
            self.assertEqual([g[3] for g in got], [os.path.join('me', 'sub', 'f')])
            self.assertEqual(got[0][0], os.stat(os.path.join(d, 'me', 'sub', 'f')).st_ino)
        finally:
            shutil.rmtree(d)

    def test_walk_stops_for_a_game(self):
        d = tempfile.mkdtemp()
        try:
            for i in range(600):
                os.makedirs(os.path.join(d, 'd%d' % i))

            def check():
                raise h.Paused()
            with self.assertRaises(h.Paused):
                list(h.walk(d, check=check))
        finally:
            shutil.rmtree(d)

    def test_changed_bytes_unreadable_counts_all(self):
        self.assertEqual(h.changed_bytes('/nonexistent/a', '/nonexistent/b', 5, 1234), 1234)


class Rule(unittest.TestCase):
    def test_oldest_first_kept_and_newest_never(self):
        ns = names(6)
        c = [p['name'] for p in h.drop_candidates(pts(ns, kept={ns[1]}))]
        self.assertEqual(c, [ns[0], ns[2], ns[3], ns[4]])
        self.assertEqual(h.drop_candidates(pts(ns[:1])), [])
        self.assertEqual(h.drop_candidates([]), [])

    def test_threshold_math(self):
        size = 500 * GB
        self.assertTrue(h.low(size, 14 * GB, 10))
        self.assertFalse(h.low(size, 50 * GB, 10))
        self.assertTrue(h.low(size, 49 * GB, 10))
        self.assertEqual(h.target_free(size, 10), 60 * GB)     # 10% + the 2-point margin
        self.assertFalse(h.low(0, 0, 10))

    def test_low_with_sizes_removes_just_enough(self):
        ns = names(10)
        sizes = {'points': {n: {'upto': (i + 1) * 10 * GB} for i, n in enumerate(ns)}, 'total': 100 * GB}
        s = dict(h.RP_DEFAULTS)
        got, why = h.plan_drop(pts(ns), sizes, 500 * GB, 14 * GB, s)
        # needs 60 - 14 = 46 GB: the five oldest (50 GB)
        self.assertEqual((got, why), (ns[:5], 'low'))

    def test_low_without_sizes_one_at_a_time(self):
        ns = names(10)
        got, why = h.plan_drop(pts(ns), {}, 500 * GB, 14 * GB, dict(h.RP_DEFAULTS))
        self.assertEqual((got, why), (ns[:1], 'low'))

    def test_once_started_it_goes_on_to_the_margin(self):
        ns = names(10)
        self.assertEqual(h.plan_drop(pts(ns), {}, 500 * GB, 54 * GB, dict(h.RP_DEFAULTS)), ([], ''))
        self.assertEqual(h.plan_drop(pts(ns), {}, 500 * GB, 54 * GB, dict(h.RP_DEFAULTS), going=True), (ns[:1], 'low'))

    def test_low_never_takes_the_newest(self):
        ns = names(3)
        sizes = {'points': {n: {'upto': 0} for n in ns}}
        got, _ = h.plan_drop(pts(ns), sizes, 500 * GB, 1 * GB, dict(h.RP_DEFAULTS))
        self.assertEqual(got, ns[:2])

    def test_off_or_enough_space_does_nothing(self):
        ns = names(10)
        self.assertEqual(h.plan_drop(pts(ns), {}, 500 * GB, 14 * GB, dict(h.RP_DEFAULTS, autoFree=False)), ([], ''))
        self.assertEqual(h.plan_drop(pts(ns), {}, 500 * GB, 200 * GB, dict(h.RP_DEFAULTS)), ([], ''))

    def test_cap(self):
        ns = names(10)
        sizes = {'points': {n: {'upto': (i + 1) * 10 * GB} for i, n in enumerate(ns)}, 'total': 150 * GB}
        s = dict(h.RP_DEFAULTS, capOn=True, capPct=20)                 # 100 GB of 500
        got, why = h.plan_drop(pts(ns), sizes, 500 * GB, 300 * GB, s)
        self.assertEqual((got, why), (ns[:5], 'cap'))
        self.assertEqual(h.plan_drop(pts(ns), dict(sizes, total=90 * GB), 500 * GB, 300 * GB, s), ([], ''))

    def test_older_than_keeps_kept(self):
        ns = names(5)
        self.assertEqual(h.older_than(pts(ns, kept={ns[0]}), ns[3]), ns[1:3])

    def test_kinds(self):
        ns = names(30)
        k = {p['name']: p['kind'] for p in pts(ns, kept={ns[0]})}
        self.assertEqual(k[ns[0]], 'kept')
        self.assertEqual(k[ns[-1]], 'hourly')
        self.assertEqual(k[ns[6]], 'hourly')        # the newest 24 of the 29 not kept
        self.assertEqual(k[ns[5]], 'daily')


class Box(unittest.TestCase):
    """A pretend /var/home with restore points (plain folders), state and settings in a temp folder."""
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.home = os.path.join(self.d, 'home')
        os.makedirs(os.path.join(self.home, 'chris'))
        self.ns = names(30)
        for n in self.ns:
            os.makedirs(os.path.join(self.home, h.SNAPDIR, n))
        self.size, self.free = 500 * GB, 14 * GB
        self.calls = []
        self.p = [mock.patch.dict(os.environ, {'HEARTH_RP_HOME': self.home}),
                  mock.patch.object(h, 'RP_STATE', os.path.join(self.d, 'state')),
                  mock.patch.object(h, 'RP_SETTINGS', os.path.join(self.d, 'etc', 'restore-points.json')),
                  mock.patch.object(h, 'RP_HOOK', os.path.join(self.d, 'etc', 'hook.conf')),
                  mock.patch.object(h, 'RP_TIMER_ON', os.path.join(self.d, 'etc', 'timer-on')),
                  mock.patch.object(h, 'drive', lambda path: (self.size, self.free)),
                  mock.patch.object(h, 'game_running', lambda proc='/proc': False),
                  mock.patch.object(h, 'run', self.fake_run),
                  mock.patch.object(h, '_root', lambda: None)]
        for x in self.p:
            x.start()

    def tearDown(self):
        for x in self.p:
            x.stop()
        shutil.rmtree(self.d)

    def fake_run(self, cmd, stdin=None, timeout=60):
        self.calls.append(cmd)
        if cmd[:3] == ['btrfs', 'subvolume', 'delete']:
            shutil.rmtree(cmd[3])
            self.free += 20 * GB
        return 0, ''

    def sizes(self, total, ns=None):
        ns = ns or self.ns
        h._save('sizes.json', {'state': 'ready', 'at': 1, 'names': ns, 'total': total,
                               'points': {n: {'alone': 0, 'upto': total if n == ns[-1] else 0} for n in ns}})

    def test_storage_summary_counts_the_snapshots(self):
        os.makedirs(os.path.join(self.home, h.KEPTDIR, '2026-11-01_0900'))
        self.sizes(440 * GB, ['2026-11-01_0900'] + self.ns)
        r = h.rp_list()
        self.assertEqual((r['count'], r['kept'], r['oldest']), (31, 1, '2026-11-01_0900'))
        self.assertEqual((r['total'], r['sizeState']), (440 * GB, 'ready'))
        self.assertTrue(r['warn'])
        self.assertEqual(r['retention'], 'Keeps 24 hourly + 14 daily')
        self.assertTrue(r['autoDue'])
        self.assertEqual(r['points'][0]['kind'], 'kept')

    def test_old_sizes_are_never_shown_as_now(self):
        self.sizes(440 * GB, self.ns[1:])                 # worked out before a point came or went
        r = h.rp_list()
        self.assertIsNone(r['total'])
        self.assertEqual(r['sizeState'], 'unknown')
        self.assertIsNone(r['points'][-1]['upto'])

    def test_working_state(self):
        h._save('sizes.json', {'state': 'working', 'pid': os.getpid()})
        self.assertEqual(h.rp_list()['sizeState'], 'working')

    def test_no_home_subvolume_says_why(self):
        with mock.patch.object(h, 'rp_home', lambda: None):
            r = h.rp_list()
        self.assertFalse(r['available'])
        self.assertIn('btrfs', r['why'])

    def test_auto_drop_frees_until_above_the_line_and_says_so(self):
        h.rp_auto()
        deleted = [os.path.basename(c[3]) for c in self.calls if c[:3] == ['btrfs', 'subvolume', 'delete']]
        # 14 GB free (under 10% of 500), each removal frees 20 GB here; once started it goes on to 10% + 2 = 60 GB:
        # three go, oldest first
        self.assertEqual(deleted, self.ns[:3])
        ev = h._load('auto.json')['events'][-1]
        self.assertEqual((ev['removed'], ev['freed'], ev['why']), (self.ns[:3], 60 * GB, 'low'))
        self.assertTrue(os.path.exists(h.RP_HOOK))
        self.assertIn('restore-points auto-start', open(h.RP_HOOK).read())
        self.assertTrue(any(c[:1] == ['systemd-run'] and 'measure' in c for c in self.calls))

    def test_auto_drop_waits_for_a_game(self):
        with mock.patch.object(h, 'game_running', lambda proc='/proc': True):
            h.rp_auto()
        self.assertFalse([c for c in self.calls if c[:3] == ['btrfs', 'subvolume', 'delete']])

    def test_auto_drop_off(self):
        os.makedirs(os.path.dirname(h.RP_SETTINGS))
        json.dump({'autoFree': False}, open(h.RP_SETTINGS, 'w'))
        h.rp_auto()
        self.assertFalse([c for c in self.calls if c[:3] == ['btrfs', 'subvolume', 'delete']])

    def test_delete_older_and_freeing(self):
        r = h.rp_delete_older(self.ns[2])
        self.assertEqual(r['deleted'], self.ns[:2])
        fr = h._load('freeing.json')
        self.assertEqual((fr['names'], fr['freeBefore'], fr['done']), (self.ns[:2], 14 * GB, False))
        self.assertTrue(any(c[:1] == ['systemd-run'] and 'sync' in c for c in self.calls))
        self.assertEqual(h.rp_list()['freeing']['soFar'], 40 * GB)     # the space really back so far, read now

    def test_delete_refuses_what_isnt_a_point(self):
        for bad in ('../../etc', '2026-12-01_0000/../x', ''):
            with self.assertRaises(h.Fail):
                h.rp_delete([bad])

    def test_the_newest_is_never_deleted_by_hand(self):
        # Red flag 2 (Dec 17): the newest restore point is your latest copy; Settings can't delete it, nor can the helper
        with self.assertRaises(h.Fail) as e:
            h.rp_delete([self.ns[-1]])
        self.assertIn('newest', str(e.exception))
        self.assertTrue(os.path.isdir(os.path.join(self.home, h.SNAPDIR, self.ns[-1])))
        self.assertFalse([c for c in self.calls if c[:3] == ['btrfs', 'subvolume', 'delete']])
        self.assertEqual(h.rp_list()['points'][-1]['protected'], 'newest')
        self.assertEqual(h.rp_list()['points'][0]['protected'], '')

    def test_delete_all_old_ones_keeps_the_newest(self):
        r = h.rp_delete_older(self.ns[-1])
        self.assertEqual(r['deleted'], self.ns[:-1])
        self.assertEqual(os.listdir(os.path.join(self.home, h.SNAPDIR)), [self.ns[-1]])

    def test_a_point_in_use_is_never_deleted(self):
        # The system started from a snapshot, or one is mounted: it stays, by hand and by the rule
        mi = os.path.join(self.d, 'mountinfo')
        used = os.path.join(self.home, h.SNAPDIR, self.ns[0])
        open(mi, 'w').write('22 1 0:30 /home/.hearth-snapshots/%s / rw - btrfs /dev/x rw\n'
                            '40 22 0:30 /x %s rw - btrfs /dev/x rw\n' % (self.ns[1], used))
        with mock.patch.object(h, 'MOUNTINFO', mi):
            self.assertEqual(h.in_use(h.rp_points(self.home)), {self.ns[0], self.ns[1]})
            for n in self.ns[:2]:
                with self.assertRaises(h.Fail):
                    h.rp_delete([n])
            self.assertEqual(h.older_than(h.rp_points(self.home), self.ns[5]), self.ns[2:5])
            h.rp_auto()
            self.assertEqual(h.rp_list()['points'][0]['protected'], 'in use')
        deleted = [os.path.basename(c[3]) for c in self.calls if c[:3] == ['btrfs', 'subvolume', 'delete']]
        self.assertNotIn(self.ns[0], deleted)
        self.assertNotIn(self.ns[1], deleted)
        self.assertEqual(deleted[0], self.ns[2])

    def test_the_heads_up_comes_before_the_line(self):
        # Free between 10% and 15%: a heads-up, before anything is removed; under 10%: low (the rule's turn)
        self.free = 70 * GB
        r = h.rp_list()
        self.assertEqual((r['soon'], r['drive']['low'], r['autoDue'], r['linePct'], r['lineFree']), (True, False, False, 10, 50 * GB))
        self.free = 80 * GB
        self.assertFalse(h.rp_list()['soon'])
        self.free = 40 * GB
        self.assertEqual((h.rp_list()['soon'], h.rp_list()['drive']['low']), (False, True))
        os.makedirs(os.path.dirname(h.RP_SETTINGS))
        json.dump({'minFreePct': 20}, open(h.RP_SETTINGS, 'w'))
        self.free = 110 * GB                               # 22%: under 20 + 5
        self.assertEqual((h.rp_list()['soon'], h.rp_list()['linePct']), (True, 20))

    def test_keep_moves_it_out_of_the_tidy_up_and_back(self):
        h.rp_keep(self.ns[0], 'on')
        self.assertTrue(os.path.isdir(os.path.join(self.home, h.KEPTDIR, self.ns[0])))
        self.assertEqual(h.rp_list()['points'][0]['kind'], 'kept')
        h.rp_auto()
        deleted = [os.path.basename(c[3]) for c in self.calls if c[:3] == ['btrfs', 'subvolume', 'delete']]
        self.assertNotIn(self.ns[0], deleted)
        h.rp_keep(self.ns[0], 'off')
        self.assertTrue(os.path.isdir(os.path.join(self.home, h.SNAPDIR, self.ns[0])))


class Settings(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp()
        self.p = [mock.patch.object(h, 'RP_SETTINGS', os.path.join(self.d, 'restore-points.json')), mock.patch.object(h, '_root', lambda: None)]
        for x in self.p:
            x.start()

    def tearDown(self):
        for x in self.p:
            x.stop()
        shutil.rmtree(self.d)

    def test_defaults_are_never_written(self):
        self.assertEqual(h.rp_settings(), {'autoFree': True, 'minFreePct': 10, 'capOn': False, 'capPct': 20})
        self.assertFalse(os.path.exists(h.RP_SETTINGS))

    def test_set_merges_one_key(self):
        json.dump({'minFreePct': 15, 'other': 'x'}, open(h.RP_SETTINGS, 'w'))
        h.rp_set('capOn', 'on')
        self.assertEqual(json.load(open(h.RP_SETTINGS)), {'minFreePct': 15, 'other': 'x', 'capOn': True})
        self.assertTrue(h.rp_settings()['capOn'])

    def test_a_damaged_file_is_left_alone(self):
        open(h.RP_SETTINGS, 'w').write('{"autoFree": fal')
        self.assertTrue(h.rp_settings()['autoFree'])
        self.assertEqual(open(h.RP_SETTINGS).read(), '{"autoFree": fal')

    def test_only_allowed_values(self):
        for k, v in (('minFreePct', '3'), ('minFreePct', '30'), ('capPct', '99'), ('autoFree', 'yes'), ('nope', 'on')):
            with self.assertRaises(h.Fail):
                h.rp_set(k, v)
        self.assertFalse(os.path.exists(h.RP_SETTINGS))

    def test_nothing_but_set_writes_settings(self):
        src = open(PATH).read()
        self.assertEqual(len(re.findall(r'merge_json\(RP_SETTINGS', src)), 1)
        self.assertNotIn('write_json(RP_SETTINGS', src)



def src(rel):
    return open(os.path.join(ROOT, rel)).read()


class Wiring(unittest.TestCase):
    """Every place that shows space shows what restore points hold, and the warning (the owner's report, Dec 12)."""
    WARN = "Deleting files won't free space while restore points still hold them"

    def test_rust_settings(self):
        sysrs = src('hosts/hearth-ui/apps/settings/src/cats/system.rs')
        more = src('hosts/hearth-ui/apps/settings/src/cats/system_more.rs')
        self.assertIn('"rp" => lx("hearth-storage-helper", &["restore-points", "list"])', sysrs)
        self.assertIn('"storage" => &["disk", "df", "oldf", "rp"]', sysrs)
        self.assertIn('"restore-points"', sysrs.split('pub const PAGES')[1].split('];')[0])
        self.assertIn('"restore-points" => restore_points(a)', more)
        self.assertEqual(more.count('for r in rp_section(a)'), 2)        # both of Storage's ways of drawing
        for w in (self.WARN, 'Free space for restore points automatically', '"delete-older"', '"keep"', '"measure-start"', 'Freeing…'):
            self.assertIn(w, more)
        self.assertIn('id: "restore-points"', src('hosts/hearth-ui/apps/settings/src/pages_list.rs'))

    def test_mantel_settings(self):
        self.assertIn('id: "restore-points", file: "SetRestorePoints.qml", cat: "system", parent: "storage"', src('hosts/linux/desktop/shell/settings-pages.js'))
        rp = src('hosts/linux/desktop/shell/RestorePoints.qml')
        self.assertIn('["restore-points", "list"]', rp)
        self.assertIn(self.WARN, rp)
        self.assertIn('RestorePoints {', src('hosts/linux/desktop/shell/SetStorage.qml'))
        page = src('hosts/linux/desktop/shell/SetRestorePoints.qml')
        for w in ('Free space for restore points automatically', 'rp.delWithOlder', 'rp.keep(', 'rp.set("minFreePct"', 'rp.set("capPct"'):
            self.assertIn(w, page)

    def test_files_find_kept_points_and_warn(self):
        for rel in ('hosts/hearth-ui/apps/files/src/app.rs', 'hosts/linux/desktop/shell/FileManager.qml'):
            s = src(rel)
            self.assertIn('.hearth-snapshots-kept/*/', s, rel)
            self.assertIn('restore-points', s, rel)
        self.assertIn('rp_warning()', src('hosts/hearth-ui/apps/files/src/menus.rs'))
        self.assertIn('"ver-settings"', src('hosts/hearth-ui/apps/files/src/menus.rs'))
        self.assertIn(self.WARN, src('hosts/hearth-ui/apps/files/src/app.rs'))
        self.assertIn('rpWarn()', src('hosts/linux/desktop/shell/FileManager.qml'))

    def test_task_manager_shows_the_real_size(self):
        tm = src('hosts/hearth-ui/apps/task-manager/src/devset.rs')
        self.assertIn('"restore-points".into(), "list".into()', tm)
        self.assertIn(self.WARN, tm)

    def test_the_desktop_starts_the_rule_and_tells(self):
        s = src('hosts/linux/desktop/shell/SpaceWatch.qml')
        self.assertIn('rpw.autoStart()', s)
        self.assertIn('"Removed " + n + " old restore point"', s)
        self.assertIn("can't be brought back", s)
        self.assertIn('openRestorePoints', src('hosts/linux/desktop/shell/shell.qml'))

    def test_the_timer_hook_never_stops_a_snapshot(self):
        s = src('os/system_files/usr/libexec/nimbus/hearth-storage-helper')
        self.assertIn("ExecStartPre=-/usr/bin/python3 %s restore-points auto-start", s)
        self.assertIn("'Nice=19', '-p', 'IOSchedulingClass=idle'", s)
        self.assertEqual(h.retention_text('hourly'), 'Keeps 24 hourly + 14 daily')
        self.assertEqual((h.HOURLY, h.DAILY), (24, 14))
        hw = src('os/system_files/usr/libexec/nimbus/hearth-hwset')
        self.assertIn('def snapshots_to_keep(names, hourly=24, daily=14)', hw)    # the retention the pages say


class LiveAndSafe(unittest.TestCase):
    """Dec 17 (the owner's list): sizes shown live, delete with a confirm and delete all old ones, the newest never
    offered for deleting, the heads-up before space runs low, the notification naming what was removed, and System
    Restore pointing at them."""
    def test_rust_settings(self):
        more = src('hosts/hearth-ui/apps/settings/src/cats/system_more.rs')
        self.assertIn('Delete all old restore points', more)
        self.assertIn('vs(x, "protected")', more)
        self.assertIn('rp_soon(', more)
        sysrs = src('hosts/hearth-ui/apps/settings/src/cats/system.rs')
        self.assertIn('"storage" | "restore-points" => 30', sysrs)     # live while the page is open, also at rest
        self.assertIn('"rpaskedfor"', more)

    def test_mantel_settings(self):
        page = src('hosts/linux/desktop/shell/SetRestorePoints.qml')
        self.assertIn('Delete all old restore points', page)
        self.assertIn('modelData.protected', page)
        rp = src('hosts/linux/desktop/shell/RestorePoints.qml')
        self.assertIn('soonText()', rp)
        self.assertIn('interval: rp.working ? 4000 : 30000', rp)

    def test_heads_up_and_named_removals(self):
        s = src('hosts/linux/desktop/shell/SpaceWatch.qml')
        self.assertIn('v.soon', s)
        self.assertIn('C: is getting low on space', s)
        self.assertIn('rangeText(e.removed)', s)

    def test_system_restore_shows_them(self):
        s = src('hosts/hearth-ui/apps/system-restore/src/main.rs')
        self.assertIn('"restore-points", "list"', s)
        self.assertIn('Snapshots of your files', s)
        self.assertIn('"--page", "restore-points"', s)


if __name__ == '__main__':
    unittest.main()
