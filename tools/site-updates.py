#!/usr/bin/env python3
"""The Hearth Store's updates in the website's Release notes (hearthos.fun/docs/releases.html).

  python3 tools/site-updates.py --catalog CATALOG.json --site site [--dates DATES.json]

Reads the Store list (catalog.json), looks up each part's GitHub release date (REST: releases/tags/part-<id>-<version>,
with GH_TOKEN or GITHUB_TOKEN when set) and writes:
  site/data/updates.json      the updates, newest first
  site/docs/releases.html     "Store updates since <the latest release>", grouped by day, as plain HTML between the
                              markers tools/build-docs.py leaves (so it works with JavaScript off)

Never listed: the Store's test list and test versions, anything marked hidden, owner-only or not public, and the
owner's private things (Ithil / Hearth AI). Run by site.yml after build-docs on every website build, so each Store
publish (store.yml runs site.yml on main) shows up.
"""
import argparse
import datetime as dt
import html
import json
import os
import re
import sys
import urllib.request
from zoneinfo import ZoneInfo

REPO = 'Dragongamer9/hearth-os'
CENTRAL = ZoneInfo('America/Chicago')
# Private or owner-only: never on the website, whatever the list says.
PRIVATE_IDS = {'hearth-ai', 'ithil'}
PRIVATE_WORDS = re.compile(r'\bithil\b', re.I)
TEST_VERSION = re.compile(r'(test|candidate|rc|beta|alpha|dev|pre)', re.I)


def is_private(app):
    if app.get('test') or app.get('hidden') or app.get('ownerOnly') or app.get('owner_only') or app.get('private'):
        return True
    if app.get('public') is False or app.get('listed') is False:
        return True
    if str(app.get('id', '')).lower() in PRIVATE_IDS or str(app.get('partId', '')).lower() in PRIVATE_IDS:
        return True
    words = ' '.join(str(app.get(k, '')) for k in ('id', 'name', 'short', 'tagline', 'card'))
    return bool(PRIVATE_WORDS.search(words))


def release_tag(part):
    m = re.search(r'/releases/download/([^/]+)/', part.get('url', ''))
    return m.group(1) if m else f"part-{part.get('id')}-{part.get('version')}"


def updates_from(catalog):
    """The public updates in the Store list: one per part, with its version and plain-words notes."""
    out = []
    for app in catalog.get('apps', []):   # catalog['tests'] is the test channel: never read
        part = app.get('part')
        if not isinstance(part, dict) or is_private(app):
            continue
        ver = str(part.get('version', '')).strip()
        notes = [str(n).strip() for n in part.get('notes', []) if str(n).strip()]
        if not ver or not notes or part.get('test') or part.get('channel', 'main') != 'main' or TEST_VERSION.search(ver):
            continue
        out.append({'id': app['id'], 'name': app.get('name') or app['id'], 'version': ver,
                    'tag': release_tag(part), 'notes': notes})
    return out


def fetch_dates(tags):
    """{tag: ISO time} from GitHub's REST API; a tag it can't find (or a pre-release) is left out."""
    token = os.environ.get('GH_TOKEN') or os.environ.get('GITHUB_TOKEN')
    dates = {}
    for tag in tags:
        req = urllib.request.Request(f'https://api.github.com/repos/{REPO}/releases/tags/{tag}',
                                     headers={'Accept': 'application/vnd.github+json', 'User-Agent': 'hearth-site'})
        if token:
            req.add_header('Authorization', f'Bearer {token}')
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                rel = json.load(r)
        except Exception as e:  # noqa: BLE001 - one missing release never stops the site
            print(f'::notice title=Latest updates::no release date for {tag} ({e})')
            continue
        if not rel.get('prerelease') and not rel.get('draft') and rel.get('published_at'):
            dates[tag] = rel['published_at']
    return dates


def day_of(iso):
    return dt.datetime.fromisoformat(iso.replace('Z', '+00:00')).astimezone(CENTRAL).date()


def sort_updates(updates, dates):
    """Dated ones newest first (then by name); undated ones last, by name."""
    for u in updates:
        u['date'] = dates.get(u['tag'])
        u['day'] = day_of(u['date']).isoformat() if u['date'] else None
    by_name = sorted(updates, key=lambda u: u['name'].lower())
    dated = sorted((u for u in by_name if u['date']), key=lambda u: u['date'], reverse=True)  # stable: names stay A-Z
    return dated + [u for u in by_name if not u['date']]


def by_day(updates):
    groups = []
    for u in updates:
        if groups and groups[-1][0] == u['day']:
            groups[-1][1].append(u)
        else:
            groups.append((u['day'], [u]))
    return groups


def day_label(day):
    if not day:
        return 'Earlier'
    d = dt.date.fromisoformat(day)
    return f'{d:%A}, {d:%B} {d.day}, {d.year}'


def render_updates(updates):
    """The Release notes' plain lists: a day heading, then each part's name, version and notes."""
    e = html.escape
    parts = []
    for day, items in by_day(updates):
        when = f'<time datetime="{e(day)}">{e(day_label(day))}</time>' if day else e(day_label(day))
        parts.append(f'<h3>{when}</h3><ul>' + ''.join(
            f'<li><b>{e(u["name"])} {e(u["version"])}</b><ul>' + ''.join(f'<li>{e(n)}</li>' for n in u['notes']) + '</ul></li>'
            for u in items) + '</ul>')
    if not parts:
        return '<p>No Store updates since this release yet.</p>'
    return '\n'.join(parts)


def since(updates, day):
    """The updates on or after a release's day (all of them when the release has no date)."""
    return [u for u in updates if not day or (u['day'] and u['day'] >= day)]


def put_between(text, name, body):
    start, end = f'<!-- {name}:start -->', f'<!-- {name}:end -->'
    i, j = text.find(start), text.find(end)
    if i < 0 or j < i:
        raise SystemExit(f'{name}: markers {start} ... {end} not found')
    return text[:i + len(start)] + '\n' + body + '\n' + text[j:]


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument('--catalog', required=True)
    ap.add_argument('--site', default='site')
    ap.add_argument('--dates', help='a {tag: ISO time} file instead of asking GitHub (tests)')
    ap.add_argument('--now', help='ISO time to build for (tests)')
    a = ap.parse_args(argv)
    catalog = json.load(open(a.catalog, encoding='utf-8'))
    now = dt.datetime.fromisoformat(a.now) if a.now else dt.datetime.now(dt.timezone.utc)
    ups = updates_from(catalog)
    dates = json.load(open(a.dates)) if a.dates else fetch_dates([u['tag'] for u in ups])
    ups = sort_updates(ups, dates)
    os.makedirs(os.path.join(a.site, 'data'), exist_ok=True)
    with open(os.path.join(a.site, 'data', 'updates.json'), 'w', encoding='utf-8') as f:
        json.dump({'generated': now.replace(microsecond=0).isoformat(), 'serial': catalog.get('serial'),
                   'updates': [{k: u[k] for k in ('id', 'name', 'version', 'date', 'day', 'notes')} for u in ups]},
                  f, indent=1, ensure_ascii=False)
        f.write('\n')

    # Release notes (built by tools/build-docs.py): the Store updates since the latest release.
    notes = os.path.join(a.site, 'docs', 'releases.html')
    if os.path.exists(notes):
        text = open(notes, encoding='utf-8').read()
        m = re.search(r'data-since="([0-9-]*)"', text)
        if m:
            open(notes, 'w', encoding='utf-8').write(
                put_between(text, 'store-updates', render_updates(since(ups, m.group(1)))))
        else:
            print('::warning title=Store updates::site/docs/releases.html has no Store updates section (tools/build-docs.py)')
    print(f'::notice title=Store updates::{len(ups)} Store updates ({sum(1 for u in ups if u["date"])} dated)')


if __name__ == '__main__':
    sys.exit(main())
