# Every KDE System Settings module as a Hearth Settings page (cats/kde.rs, hearth-kde-settings, kde-settings.json;
# docs/mockups/checklists/settings-kde-all.md). KDE's files come from settings-kde-all/config (a Plasma user's),
# what KDE's programs would answer (installed themes, on Plasma or not) from settings-kde-all/*.json. Opening a page
# writes nothing: checked below.
S="$BIN/hearth-settings-app"
KF="$ROOT/.github/scripts/hearth-apps-rust-shots.d/settings-kde-all"
KC=/tmp/kde-cfg
rm -rf "$KC"; mkdir -p "$KC"; cp -a "$KF/config/." "$KC/"
( cd "$KC" && find . -type f | sort | xargs sha256sum ) > /tmp/kde-cfg.before
# The answers as a copy, with what only this machine can give: real font files for the previews, the store's pictures.
KX=/tmp/kde-fx; rm -rf "$KX"; cp -a "$KF" "$KX"
python3 - "$KX" <<'PY'
import json, subprocess, sys, os
d = sys.argv[1]
out = subprocess.run(['fc-list', '-f', '%{family[0]}|%{style[0]}|%{file}\\n'], capture_output=True, text=True).stdout
files = {}
for l in out.splitlines():
    p = l.split('|')
    if len(p) == 3 and p[0] not in files and p[1].lower() in ('regular', 'book', 'roman'):
        files[p[0]] = p[2]
f = json.load(open(os.path.join(d, 'fonts.json')))
f['files'] = dict(sorted(files.items())[:40])
f['families'] = sorted(f['files'])
f['count'] = len(f['families'])
json.dump(f, open(os.path.join(d, 'fonts.json'), 'w'))
try:
    from PIL import Image, ImageDraw
    os.makedirs('/tmp/kde-store-thumbs', exist_ok=True)
    cols = json.load(open(os.path.join(d, 'store-thumb-colours.json')))
    for it, c in zip(json.load(open(os.path.join(d, 'store-lookandfeel.json')))['items'], cols):
        im = Image.new('RGB', (380, 192), tuple(c)); dr = ImageDraw.Draw(im)
        dr.rectangle([20, 20, 360, 44], fill=tuple(min(255, x + 60) for x in c)); dr.rectangle([20, 150, 360, 172], fill=(20, 20, 24))
        dr.rectangle([40, 64, 200, 136], fill=(240, 240, 245)); dr.text((50, 90), it['name'], fill=(30, 30, 30))
        im.save(it['thumb'])
except Exception as e:
    print('no store pictures:', e)
PY
kde() { # NAME ARGS...: a picture with KDE's files and answers
  name=$1; shift
  run "$name" hearth-settings 0 env XDG_CONFIG_HOME="$KC" HEARTH_KDE_FIXTURE="$KX" HEARTH_SETTINGS_FIXTURES="$KX" HEARTH_PADTEST_FIXTURE="$KX/padtest.json" XDG_CURRENT_DESKTOP=KDE "$S" "$@"
}
# Batch 1: workspace and looks, screen locking, session, renderer, feedback.
# Batch 2: task switcher, KRunner, web search keywords, app updates, Trash, connection preferences, KWin scripts,
# KDE's background services, activities, your folders, device actions.
kde kde-24-trash --page kde-trash
kde kde-29-locations --page kde-locations
# Batch 3: day and night times, Plasma's on-screen keyboard, controllers in KDE, music CDs, remote desktop (RDP), the
# rest of the Info Center.
# Batch 4: KDE shortcuts (one app open, and a search), push services, colour profiles, font management.
kde kde-63-colord --page kde-colord
# The parts the owner asked for on Nov 20: Get New… from the KDE Store, your own command shortcuts, Gotify / NextPush
# and RDP users (passwords to KDE Wallet only), a font's preview, editing a system device action, activities' icon,
# shortcut and memory, the live controller test, Calibrate HDR in Hearth's own steps.
# The lower part of the long pages (the focus on their last rows scrolls them there).
# Long lists open over the page (A / a click on the name).
# The controller look: the focused row, ‹ name › for lists.
# The controller moving and changing a choice (only in a copy of the files, put back after).
# On labwc (not KDE Plasma): the pages say so, and still save.
mkdir -p /tmp/kde-labwc; cp "$KF"/*.json /tmp/kde-labwc/; echo '{"plasma": false, "desktop": "Hearth"}' > /tmp/kde-labwc/status.json
run kde-16-labwc-screenlock hearth-settings 0 env XDG_CONFIG_HOME="$KC" HEARTH_KDE_FIXTURE=/tmp/kde-labwc XDG_CURRENT_DESKTOP=Hearth "$S" --page kde-screenlock
run kde-17-labwc-workspace hearth-settings 0 env XDG_CONFIG_HOME="$KC" HEARTH_KDE_FIXTURE=/tmp/kde-labwc XDG_CURRENT_DESKTOP=Hearth "$S" --page kde-workspace
( cd "$KC" && find . -type f | sort | xargs sha256sum ) > /tmp/kde-cfg.after
cmp -s /tmp/kde-cfg.before /tmp/kde-cfg.after && echo "::notice title=KDE pages::opening every page wrote nothing" || echo "::error title=KDE pages::opening a page changed KDE's files: $(diff /tmp/kde-cfg.before /tmp/kde-cfg.after | tr '\n' '|' | cut -c1-600)"
# A file that can't be read is never written over: the page says so and its rows can't be changed.
printf '[org.kde.kdecoration2\nlibrary=org.kde.breeze\0' > "$KC/kwinrc"
