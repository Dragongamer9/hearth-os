"""The website's "Latest updates" (tools/site-updates.py): newest first, grouped by day, never private or test
entries, and everything escaped."""
import importlib.util
import json
import os
import shutil
import tempfile
import unittest

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..')
spec = importlib.util.spec_from_file_location('site_updates', os.path.join(ROOT, 'tools', 'site-updates.py'))
su = importlib.util.module_from_spec(spec)
spec.loader.exec_module(su)


def part(pid, ver, notes, **kw):
    return dict({'id': pid, 'name': pid.title(), 'part': {'id': pid, 'version': ver, 'notes': notes,
                 'url': f'https://github.com/x/y/releases/download/part-{pid}-{ver}/{pid}.tar.gz'}}, **kw)


CATALOG = {'serial': 7, 'apps': [
    part('alpha', '1.18.2', ['Old fix']),
    part('beta', '1.18.3', ['<script>alert(1)</script> & more']),
    part('gamma', '1.18.1', ['Same day as beta']),
    part('nodate', '1.18.1', ['No release found']),
    part('hearth-ai', '1.18.1', ['Ithil remembers']),
    part('secret', '1.18.1', ['x'], hidden=True),
    part('mine', '1.18.1', ['x'], ownerOnly=True),
    part('closed', '1.18.1', ['x'], public=False),
    part('moon', '1.18.1', ['x'], tagline='Ithil, on your PC'),
    part('flagged', '1.18.1', ['x'], test=True),
    part('cand', '1.18.4-candidate', ['x']),
    part('empty', '1.18.1', []),
    {'id': 'noparts', 'name': 'No part'},
], 'tests': [part('test-alpha', '1.18.9', ['test channel'])]}
DATES = {'part-alpha-1.18.2': '2026-12-10T15:00:00Z', 'part-beta-1.18.3': '2026-12-12T21:00:00Z',
         'part-gamma-1.18.1': '2026-12-12T18:00:00Z',
         # 03:00 UTC on the 13th is still the 12th in US Central
         'part-cand-1.18.4-candidate': '2026-12-13T03:00:00Z'}


class SiteUpdates(unittest.TestCase):
    def ups(self):
        return su.sort_updates(su.updates_from(CATALOG), DATES)

    def test_private_hidden_and_test_entries_never_listed(self):
        ids = [u['id'] for u in self.ups()]
        self.assertEqual(sorted(ids), ['alpha', 'beta', 'gamma', 'nodate'])

    def test_newest_first_undated_last(self):
        self.assertEqual([u['id'] for u in self.ups()], ['beta', 'gamma', 'alpha', 'nodate'])

    def test_grouped_by_central_day(self):
        self.assertEqual(su.day_of('2026-12-13T03:00:00Z').isoformat(), '2026-12-12')
        groups = su.by_day(self.ups())
        self.assertEqual([(d, [u['id'] for u in items]) for d, items in groups],
                         [('2026-12-12', ['beta', 'gamma']), ('2026-12-10', ['alpha']), (None, ['nodate'])])

    def test_escaped(self):
        out = su.render_updates(self.ups())
        self.assertNotIn('<script>', out)
        self.assertIn('&lt;script&gt;alert(1)&lt;/script&gt; &amp; more', out)
        self.assertIn('Saturday, December 12, 2026', out)

    def test_home_limit(self):
        out = su.render_updates(self.ups(), limit_days=1, limit=1)
        self.assertIn('Beta', out)
        self.assertNotIn('Gamma', out)

    def test_highlights_only_this_week(self):
        import datetime as dt
        hl = [{'date': '2026-12-12', 'title': 'a', 'text': 'b'}, {'date': '2026-12-01', 'title': 'old', 'text': 'x'}]
        now = dt.datetime(2026, 12, 13, 2, tzinfo=dt.timezone.utc)
        self.assertEqual([h['title'] for h in su.week_highlights(hl, now)], ['a'])
        self.assertIn('Arriving', su.render_highlights([{'date': '2026-12-12', 'status': 'arriving', 'title': '<b>', 'text': 'x'}]))
        self.assertIn('&lt;b&gt;', su.render_highlights([{'date': '2026-12-12', 'title': '<b>', 'text': 'x'}]))

    def test_whole_run_on_a_copy_of_the_site(self):
        tmp = tempfile.mkdtemp()
        try:
            site = os.path.join(tmp, 'site')
            shutil.copytree(os.path.join(ROOT, 'site'), site, ignore=shutil.ignore_patterns('img', 'fonts', 'music', 'docs'))
            cat, dates = os.path.join(tmp, 'c.json'), os.path.join(tmp, 'd.json')
            json.dump(CATALOG, open(cat, 'w'))
            json.dump(DATES, open(dates, 'w'))
            su.main(['--catalog', cat, '--site', site, '--dates', dates, '--now', '2026-12-12T22:00:00+00:00'])
            data = json.load(open(os.path.join(site, 'data', 'updates.json')))
            self.assertEqual([u['id'] for u in data['updates']], ['beta', 'gamma', 'alpha', 'nodate'])
            page = open(os.path.join(site, 'updates', 'index.html')).read()
            home = open(os.path.join(site, 'index.html')).read()
            for text in (page, json.dumps(data)):
                self.assertNotIn('Ithil', text)
                self.assertNotIn('test channel', text)
            self.assertIn('Beta', page)
            self.assertIn('<section id="this-week">', home)
            # Still exactly one set of markers after a second run
            su.main(['--catalog', cat, '--site', site, '--dates', dates, '--now', '2026-12-30T22:00:00+00:00'])
            home = open(os.path.join(site, 'index.html')).read()
            self.assertEqual(home.count('<!-- updates:start -->'), 1)
            self.assertIn('<section id="this-week" hidden>', home)
        finally:
            shutil.rmtree(tmp)


if __name__ == '__main__':
    unittest.main()
