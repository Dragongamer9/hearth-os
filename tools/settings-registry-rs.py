#!/usr/bin/python3
"""Writes hosts/hearth-ui/apps/settings/src/pages_list.rs from Mantel's page registry
(hosts/linux/desktop/shell/settings-pages.js, plus the KDE pages in kde-settings.json): every page's id, category, label, line, search words, parent, and
whether it's hidden or a landing. Run it again when settings-pages.js changes (the Rust Settings app's
test checks they agree)."""
import json, os, re, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
src = os.path.join(ROOT, 'hosts/linux/desktop/shell/settings-pages.js')
out = os.path.join(ROOT, 'hosts/hearth-ui/apps/settings/src/pages_list.rs')
js = open(src, encoding='utf-8').read().replace('.pragma library', '')
node = 'var module={};' + js + ';console.log(JSON.stringify({c:CATEGORIES,p:PAGES,a:ALIASES}))'
try:
    data = json.loads(subprocess.check_output(['node', '-e', node]))
except (OSError, subprocess.CalledProcessError):
    sys.exit('node is needed to read settings-pages.js')
def lit(s):
    return json.dumps(s or '', ensure_ascii=False)
lines = ['// Written by tools/settings-registry-rs.py from hosts/linux/desktop/shell/settings-pages.js: do not edit by hand.',
         'use crate::registry::Page;', '', '#[rustfmt::skip]', 'pub const CATEGORIES: &[(&str, &str, &str)] = &[']
for c in data['c']:
    lines.append('    (%s, %s, %s),' % (lit(c['id']), lit(c['label']), lit(c['landing'])))
lines += ['];', '', '/// The sections under the side list\'s "Hearth" divider (red flag 24): every Hearth feature in its own section.',
          'pub const HEARTH_CATS: &[&str] = &[%s];' % ', '.join(lit(c['id']) for c in data['c'] if c.get('group') == 'hearth')]
lines += ['', '#[rustfmt::skip]', 'pub const PAGES: &[Page] = &[']
# The Rust app's own pages for KDE's System Settings modules (cats/kde.rs; not Mantel's): after Mantel's.
kde = os.path.join(ROOT, 'hosts/linux/desktop/shell/kde-settings.json')
if os.path.exists(kde):
    data['p'] = data['p'] + [dict(p, hidden=p.get('hidden', False)) for p in json.load(open(kde, encoding='utf-8'))['pages']]
# The Rust app's own pages that Mantel's registry hasn't got (labwc's Windows & desktops, Nov 28): before KWin's.
RUST_ONLY = [{'id': 'windows', 'cat': 'pers', 'together': 'Windows & desktops', 'label': 'Windows & desktops', 'desc': 'Virtual desktops, focus, snapping, VRR and tearing for games',
              'words': 'windows desktops virtual workspaces focus follows mouse raise snapping snap edges corners maximize vrr freesync adaptive sync tearing games labwc'}]
at = next((i for i, p in enumerate(data['p']) if p['id'] == 'desktop-layout'), len(data['p']))
data['p'] = data['p'][:at] + RUST_ONLY + data['p'][at:]
# An app with a window of its own (Trivet, the G15's): not a page here; its old name opens the app.
own = [p for p in data['p'] if p.get('app')]
data['p'] = [p for p in data['p'] if not p.get('app')]
# Family and friends (Moonlight on their devices): only the Rust app has it, a part of Remote play.
data['p'].append({'id': 'family', 'cat': 'remote', 'parent': 'remote-play-desktop', 'label': 'Family and friends', 'desc': 'Let family and friends connect to this PC with Moonlight, and connect to theirs',
                  'words': 'family friends moonlight sunshine invite pin connect share play together'})
for p in data['p']:
    if p['id'] == 'firebox':
        p['parent'] = 'windows'
seen = set()
for p in data['p']:
    if p['id'] in seen:
        continue
    seen.add(p['id'])
    lines.append('    Page { id: %s, cat: %s, label: %s, desc: %s, words: %s, parent: %s, hidden: %s, landing: %s, live: %s, together: %s, window: %s },' % (
        lit(p['id']), lit(p['cat']), lit(p['label']), lit(p.get('desc')), lit(p.get('words')), lit(p.get('parent')),
        'true' if p.get('hidden') else 'false', 'true' if p.get('landing') else 'false', 'true' if p.get('live') else 'false', lit(p.get('together')), 'true' if p.get('window') else 'false'))
lines += ['];', '', '/// An app with its own window: (its page before, its name, what starts it, its line, search words).', '#[rustfmt::skip]',
          'pub const OWN_APPS: &[(&str, &str, &str, &str, &str)] = &[']
for p in own:
    lines.append('    (%s, %s, %s, %s, %s),' % (lit(p['id']), lit(p['label']), lit(p['app']), lit(p.get('desc')), lit(p.get('words'))))
lines += ['];', '', '/// Old page names, and the page that has it now.', '#[rustfmt::skip]', 'pub const ALIASES: &[(&str, &str)] = &[']
lines += ['    (%s, %s),' % (lit(a), lit({'desktop-layout': 'windows'}.get(b, b) if a.startswith('kwin-') else b)) for a, b in data['a'].items() if ':' not in a]
lines += ['];', '']
open(out, 'w', encoding='utf-8').write('\n'.join(lines))
print('%d categories, %d pages -> %s' % (len(data['c']), len(seen), os.path.relpath(out, ROOT)))
