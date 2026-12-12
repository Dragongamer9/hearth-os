#!/usr/bin/env python3
"""The website's "Latest updates" and "New this week" (hearthos.fun), built from the Hearth Store's list.

  python3 tools/site-updates.py --catalog CATALOG.json --site site [--dates DATES.json]

Reads the Store list (catalog.json), looks up each part's GitHub release date (REST: releases/tags/part-<id>-<version>,
with GH_TOKEN or GITHUB_TOKEN when set) and writes:
  site/data/updates.json      the updates, newest first (what the pages show)
  site/index.html             "New this week" and the newest few updates, as plain HTML between the markers
  site/updates/index.html     every update, grouped by day
so the pages work with JavaScript off. "New this week" comes from the hand-kept site/data/highlights.json.

Never listed: the Store's test list and test versions, anything marked hidden, owner-only or not public, and the
owner's private things (Ithil / Hearth AI). Run by site.yml on every website build, so each Store publish shows up.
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
HOME_DAYS = 3          # days of updates on the home page
HOME_MAX = 8           # and at most this many there
WEEK = dt.timedelta(days=7)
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


def render_updates(updates, limit_days=None, limit=None, h='h3'):
    e = html.escape
    groups = by_day(updates)
    if limit_days:
        groups = [g for g in groups if g[0]][:limit_days] or groups[:1]
    parts, shown = [], 0
    for day, items in groups:
        if limit:
            items = items[:max(0, limit - shown)]
        if not items:
            break
        shown += len(items)
        when = f'<time datetime="{e(day)}">{e(day_label(day))}</time>' if day else e(day_label(day))
        parts.append(f'<div class="upday"><{h} class="when">{when}</{h}><ul class="uplist">')
        for u in items:
            notes = ''.join(f'<li>{e(n)}</li>' for n in u['notes'])
            parts.append(f'<li class="card up"><p class="upname"><b>{e(u["name"])}</b> <span class="tag next">{e(u["version"])}</span></p>'
                         f'<ul class="upnotes">{notes}</ul></li>')
        parts.append('</ul></div>')
    if not parts:
        return '<p class="lede">No Store updates to show right now.</p>'
    return '\n'.join(parts)


def week_highlights(highlights, now):
    today = now.astimezone(CENTRAL).date()
    keep = [h for h in highlights if today - dt.date.fromisoformat(h['date']) < dt.timedelta(days=7)
            and today >= dt.date.fromisoformat(h['date'])]
    return sorted(keep, key=lambda h: h['date'], reverse=True)


def render_highlights(items):
    e = html.escape
    cards = []
    for h in items:
        tag = '<span class="tag next">Arriving</span>' if h.get('status') == 'arriving' else '<span class="tag now">New</span>'
        cards.append(f'<div class="card" data-date="{e(h["date"])}">{tag}<h3>{e(h["title"])}</h3><p>{e(h["text"])}</p></div>')
    return '\n'.join(cards)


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
    hl_path = os.path.join(a.site, 'data', 'highlights.json')
    highlights = json.load(open(hl_path, encoding='utf-8')).get('highlights', []) if os.path.exists(hl_path) else []
    week = week_highlights(highlights, now)

    os.makedirs(os.path.join(a.site, 'data'), exist_ok=True)
    with open(os.path.join(a.site, 'data', 'updates.json'), 'w', encoding='utf-8') as f:
        json.dump({'generated': now.replace(microsecond=0).isoformat(), 'serial': catalog.get('serial'),
                   'updates': [{k: u[k] for k in ('id', 'name', 'version', 'date', 'day', 'notes')} for u in ups]},
                  f, indent=1, ensure_ascii=False)
        f.write('\n')

    index = os.path.join(a.site, 'index.html')
    text = open(index, encoding='utf-8').read()
    text = put_between(text, 'highlights', render_highlights(week))
    text = put_between(text, 'updates', render_updates(ups, HOME_DAYS, HOME_MAX))
    # With nothing new this week the section stays out of the way.
    text = re.sub(r'<section id="this-week"( hidden)?', '<section id="this-week"' + ('' if week else ' hidden'), text)
    open(index, 'w', encoding='utf-8').write(text)

    page = os.path.join(a.site, 'updates', 'index.html')
    text = open(page, encoding='utf-8').read()
    open(page, 'w', encoding='utf-8').write(put_between(text, 'updates', render_updates(ups, h='h2')))
    print(f'::notice title=Latest updates::{len(ups)} Store updates ({sum(1 for u in ups if u["date"])} dated), '
          f'{len(week)} new this week')


if __name__ == '__main__':
    sys.exit(main())
