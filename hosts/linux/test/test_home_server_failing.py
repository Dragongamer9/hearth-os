"""The owner's bugs on chris-hearth (Hearth 1.18, Dec 12, 2026), red flag 23:

1. Jellyfin was on (its timer enabled, the helper saying "started jellyfin again (it was on)") but failed every start
   since boot: hearth-etc-guard (the boot-time generator) put an EMPTY hearth.conf of the same name in
   /run/systemd/generator.early, which comes before /etc, so Hearth's real drop-in (User=, the real ExecStart, the
   firewall's ExecStartPre) was left out and the unit's ExecStart=/bin/false ran. Settings said Starting.
   Now the home server helper loads the settings again (a daemon-reload: the generator runs again and sees the
   program) when its programs are there, never says "started again" for a start that didn't stay up, and Settings
   shows "On, but failing to start: <why>" with Try again and Show log.
2. "Only reachable through Tailscale" let in only lo and tailscale0, so paired devices couldn't reach Jellyfin through
   Hearth Link: the rule lets hearth0 in too, rules saved before that are fixed on disk at the next helper run, and
   Settings shows each service's .hearth address."""
import sys
sys.dont_write_bytecode = True
import json
import os
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from test_hearth_home_server import Base, hh, hs, ROOT  # noqa: E402

JELLYFIN_REAL = ('# Hearth home server: the media server (hearth-home-server-helper). Settings › Home server › Services.\n'
                 '[Service]\nUser=chris\nExecStart=\nExecStart=%s --datadir /var/lib/hearth/jellyfin/data\n'
                 'ExecStartPre=+/usr/sbin/nft -f /etc/hearth/home-server.nft\n')
# What systemctl show said on the owner's PC (the drop-in left out: the unit's own placeholder ran).
OWNER_PROPS = {'LoadState': 'loaded', 'ActiveState': 'failed', 'SubState': 'failed', 'Result': 'start-limit-hit',
               'NRestarts': '4', 'ExecMainStatus': '1',
               'ExecStart': '{ path=/bin/false ; argv[]=/bin/false ; ignore_errors=no ; start_time=[n/a] ; stop_time=[n/a] ; pid=0 ; code=(null) ; status=0/0 }'}
RUNNING = {'LoadState': 'loaded', 'ActiveState': 'active', 'SubState': 'running', 'Result': 'success', 'NRestarts': '0'}


class Guarded(Base):
    def setUp(self):
        super().setUp()
        for k in ('APP_DROPIN', 'APPS_DIR', 'SERVICES_STATE'):
            self.saved[k] = getattr(hh, k)
        hh.APP_DROPIN = os.path.join(self.etc, 'systemd/system/%s.service.d/hearth.conf')
        hh.APPS_DIR = os.path.join(self.d, 'apps')
        hh.SERVICES_STATE = os.path.join(self.d, 'run', 'services.json')
        for k in ('unit_show', 'app_installed', 'unit_active', 'label_program'):
            self.saved_fns[k] = getattr(hh, k)
        hh.app_installed = lambda n: True
        hh.label_program = lambda d: None
        self.prog = os.path.join(self.d, 'apps', 'jellyfin', 'jellyfin', 'jellyfin')
        os.makedirs(os.path.dirname(self.prog))
        open(self.prog, 'w').close()
        self.real = hh.APP_DROPIN % 'hearth-jellyfin'
        os.makedirs(os.path.dirname(self.real))
        with open(self.real, 'w') as f:
            f.write(JELLYFIN_REAL % self.prog)
        self.early = os.path.join(hh.GUARD_EARLY, 'hearth-jellyfin.service.d', 'hearth.conf')
        os.makedirs(os.path.dirname(self.early))
        open(self.early, 'w').close()          # what hearth-etc-guard wrote at boot: empty, the same name
        self.props = dict(OWNER_PROPS)
        hh.unit_show = lambda unit: dict(self.props) if unit == 'hearth-jellyfin.service' else dict(RUNNING)
        hh.unit_active = lambda unit: self.props.get('ActiveState') == 'active' if unit == 'hearth-jellyfin.service' else True
        self.reloads = 0
        orig_run = hh.run

        def run(cmd, *a, **k):
            if cmd[:2] == ['systemctl', 'daemon-reload']:
                # A reload runs the generators again: the guard sees the program now and writes nothing.
                self.reloads += 1
                if os.path.exists(self.prog) and os.path.exists(self.early):
                    os.remove(self.early)
            if cmd[:2] in (['systemctl', 'start'], ['systemctl', 'restart']) and not hh.guard_hidden('hearth-jellyfin'):
                self.props = dict(RUNNING)
            return orig_run(cmd, *a, **k)
        hh.run = run

    def test_the_guards_empty_file_hiding_jellyfins_drop_in_is_found(self):
        self.assertTrue(hh.guard_hidden('hearth-jellyfin'))
        self.assertFalse(hh.guard_hidden('hearth-ollama'), 'no drop-in of its own: nothing hidden')
        with open(self.early, 'w') as f:
            f.write('[Service]\nUser=chris\n')
        self.assertFalse(hh.guard_hidden('hearth-jellyfin'), 'a file with settings is not the guard\'s empty one')

    def test_settings_loaded_again_once_its_program_is_there(self):
        healed, still = hh.heal_guard(['jellyfin'])
        self.assertEqual(healed, ['jellyfin'])
        self.assertEqual(still, [])
        self.assertEqual(self.reloads, 1)
        self.assertFalse(os.path.exists(self.early))

    def test_no_reload_while_its_program_is_still_missing(self):
        os.remove(self.prog)
        healed, still = hh.heal_guard(['jellyfin'])
        self.assertEqual((healed, still), ([], ['jellyfin']))
        self.assertEqual(self.reloads, 0, 'a reload would only write the same empty file again')

    def test_coming_back_by_itself_heals_and_says_only_what_happened(self):
        st, did = {}, []
        hh.bring_back({'media': {'on': True}, 'ai': {'on': False}}, False, [], did, st, 1000)
        self.assertTrue(any('loaded jellyfin' in d for d in did), did)
        self.assertIn('started jellyfin again (it was on)', did)
        self.assertNotIn('jellyfin', st.get('failing', {}))

    def test_never_started_again_when_it_didnt_stay_up(self):
        os.remove(self.prog)                   # still hidden: the placeholder runs and fails
        st, did = {}, []
        hh.bring_back({'media': {'on': True}, 'ai': {'on': False}}, False, [], did, st, 1000)
        self.assertNotIn('started jellyfin again (it was on)', did, 'the owner saw this while it failed every start')
        self.assertTrue(any(d.startswith('tried to start jellyfin again') for d in did), did)
        self.assertIn('jellyfin', st['failing'])

    def test_try_again_heals_and_is_ok_only_if_it_stays_up(self):
        r = hh.app_fix('jellyfin')
        self.assertTrue(r['ok'], r)
        self.assertTrue(r['reloaded'])
        hh.unit_show = lambda unit: dict(OWNER_PROPS, ExecStart='/var/lib/x', Result='exit-code')
        r = hh.app_fix('jellyfin')
        self.assertFalse(r['ok'])
        self.assertIn('stopped again', r['error'])

    def test_try_again_says_what_is_missing_when_it_cant_heal(self):
        os.remove(self.prog)
        r = hh.app_fix('jellyfin')
        self.assertFalse(r['ok'])
        self.assertIn(self.prog, r['error'])
        self.assertIn('Turn it off and on', r['error'])

    def test_show_log_reads_only_hearths_services(self):
        r = hh.app_log('jellyfin')
        self.assertTrue(r['ok'])
        self.assertTrue(self.rec.ran('journalctl', '-u', 'hearth-jellyfin.service'))
        with self.assertRaises(hh.Fail):
            hh.app_log('sshd')


class Reasons(unittest.TestCase):
    CASES = [
        (OWNER_PROPS, False, "its settings weren't loaded"),
        (OWNER_PROPS, True, "start-up check left out its settings"),
        (dict(OWNER_PROPS, ExecStart='/x/jellyfin'), False, '5 times in a row'),
        ({'ActiveState': 'activating', 'SubState': 'auto-restart', 'Result': 'exit-code', 'ExecMainStatus': '1'}, False, 'exit code 1'),
        ({'ActiveState': 'failed', 'Result': 'signal'}, False, 'crashed'),
        ({'ActiveState': 'failed', 'Result': 'timeout'}, False, 'too long'),
        (RUNNING, True, ''),
        ({'ActiveState': 'activating', 'SubState': 'start'}, False, ''),
        ({'ActiveState': 'inactive', 'Result': 'success'}, False, ''),   # not started yet (its timer): not failing
    ]

    def test_helper_and_settings_say_the_same(self):
        for props, hidden, want in self.CASES:
            a, b_ = hh.fail_reason(props, hidden), hs.fail_reason(props, hidden)
            self.assertEqual(a, b_, props)
            if want:
                self.assertIn(want, a, props)
            else:
                self.assertEqual(a, '', props)


class SettingsState(unittest.TestCase):
    def setUp(self):
        self.saved = {k: getattr(hs, k) for k in ('unit_show', 'guard_hidden', 'unit_active', 'hearth_me', 'SYS_NET')}

    def tearDown(self):
        for k, v in self.saved.items():
            setattr(hs, k, v)

    def test_on_but_failing_is_never_shown_as_starting(self):
        hs.unit_show = lambda u: dict(OWNER_PROPS)
        hs.guard_hidden = lambda u: True
        a = hs.app_health({'on': True, 'installed': True, 'paused': False}, 'hearth-jellyfin')
        self.assertFalse(a['active'])
        self.assertTrue(a['failing'])
        self.assertIn('left out its settings', a['failReason'])
        a = hs.app_health({'on': False, 'installed': True, 'paused': False}, 'hearth-jellyfin')
        self.assertFalse(a['failing'], 'off is just off')
        hs.unit_show = lambda u: dict(RUNNING)
        hs.guard_hidden = lambda u: False
        a = hs.app_health({'on': True, 'installed': True, 'paused': False}, 'hearth-jellyfin')
        self.assertTrue(a['active'])
        self.assertFalse(a['failing'])

    def test_the_hearth_address_is_this_pcs_live_name(self):
        hs.hearth_me = lambda: ('chris-hearth.hearth', '10.77.0.5')
        self.assertEqual(hs.hearth_url(8096), 'http://chris-hearth.hearth:8096')
        hs.hearth_me = lambda: ('', '')
        hs.SYS_NET = '/nonexistent'
        self.assertEqual(hs.hearth_url(8096), '', 'no Hearth network here: no address shown')

    def test_settings_pages_show_failing_and_the_hearth_address(self):
        rs = (ROOT / 'hosts/hearth-ui/apps/settings/src/cats/hs/services.rs').read_text()
        qml = (ROOT / 'hosts/linux/desktop/shell/SetHomeServices.qml').read_text()
        for text in (rs, qml):
            self.assertIn('On, but failing to start', text)
            self.assertIn('svc-fix', text)
            self.assertIn('svc-log', text)
            self.assertIn('hearthUrl', text)
            self.assertIn('on Hearth Link', text)
        for p in ('hosts/hearth-ui/apps/settings/src/cats/net_ts.rs', 'hosts/linux/desktop/shell/SetHomeTailscale.qml',
                  'hosts/linux/desktop/shell/settings-index.js'):
            t = (ROOT / p).read_text()
            self.assertIn('Only reachable through Hearth Link', t, p)
            self.assertNotIn('Only reachable through Tailscale', t, p)


class HearthLinkRule(Base):
    LINE = 'iifname { "lo", "tailscale0", "hearth0" } accept'

    def test_the_rule_lets_in_hearth_link_tailscale_and_this_pc(self):
        text = hh.nft_text([8096, 8188, 8890, 11434], [7359])
        self.assertIn(self.LINE, text)
        self.assertIn('"Only reachable through Hearth Link"', text)
        self.assertLess(text.index(self.LINE), text.index('tcp dport { 8096, 8188, 8890, 11434 } counter drop'))
        self.assertIn(self.LINE, hh.rd_nft_text())

    def test_a_rule_saved_before_hearth_link_is_fixed_on_disk(self):
        old = ('#!/usr/sbin/nft -f\n# Hearth home server: "Only reachable through Tailscale" (Settings > Home server). Written by\n'
               '# hearth-home-server-helper; turning it off deletes this table.\ntable inet hearth_home_server\n'
               'delete table inet hearth_home_server\ntable inet hearth_home_server {\n\tchain input {\n'
               '\t\ttype filter hook input priority -10; policy accept;\n\t\tiifname { "lo", "tailscale0" } accept\n'
               '\t\ttcp dport { 8096, 8188, 8890, 11434 } counter drop\n\t}\n}\n')
        os.makedirs(os.path.dirname(hh.NFT_FILE), exist_ok=True)
        with open(hh.NFT_FILE, 'w') as f:
            f.write(old)
        self.rec.tools = set(self.rec.tools) | {'nft'}
        self.assertEqual(hh.nft_refresh(), [hh.NFT_FILE])
        new = Path(hh.NFT_FILE).read_text()
        self.assertIn(self.LINE, new)
        self.assertIn('tcp dport { 8096, 8188, 8890, 11434 } counter drop', new, 'the same ports')
        self.assertTrue(self.rec.ran('nft', '-f', hh.NFT_FILE), 'loaded again now')
        self.assertEqual(hh.nft_refresh(), [], 'once: it stays fixed after restarts')

    def test_services_run_fixes_it(self):
        os.makedirs(os.path.dirname(hh.RD_NFT_FILE), exist_ok=True)
        with open(hh.RD_NFT_FILE, 'w') as f:
            f.write('table inet hearth_remote_desktop {\n\tchain input {\n\t\tiifname { "lo", "tailscale0" } accept\n\t}\n}\n')
        self.assertEqual(hh.nft_refresh(), [hh.RD_NFT_FILE])
        self.assertIn(self.LINE, Path(hh.RD_NFT_FILE).read_text())
        self.assertIn('nft_refresh()', (ROOT / 'os/system_files/usr/libexec/nimbus/hearth-home-server-helper').read_text().split('def services_run', 1)[1].split('\ndef ', 1)[0])


if __name__ == '__main__':
    unittest.main()
